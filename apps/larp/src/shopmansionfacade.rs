//! The hidden walls of a finished house. Behind its glass and stone stand
//! invisible partitions which stop the player. They are checked in a pass of
//! their own after the decks and walls. Also measures how much glass shows.
use super::super::mansionplan::Rect;
use super::{
    BATCH, Extra, ORIGIN, Prop, Sample, WALL_HEIGHT, choice::Side, finish, floor, jamb, luxe, mm3,
    oak, sheet, ship, style, tread,
};

/// Which hidden walls still have to prove they stop the player.
#[derive(Clone, Default)]
pub(super) struct Front {
    supports: Vec<(usize, [f32; 2], Extra)>,
    /// The models of the floors with walls and piers in them.
    shells: Vec<Extra>,
    fitted: Vec<Extra>,
    pub panes: usize,
    hidden: Vec<[u64; 2]>,
    checked: usize,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Step {
    More,
    Passed,
    Failed,
}

impl Front {
    /// A hidden wall and the survey ray of its own which has to meet it.
    pub fn support(&mut self, level: usize, center: [f32; 2], wall: Extra) {
        self.supports.push((level, center, wall));
    }

    /// The panes and piers which have to stand where they were asked.
    pub fn fit(&mut self, parts: Vec<Extra>) {
        self.fitted = parts;
    }

    /// The house has these models in place of its shell, and only `rest` of its
    /// pieces. What stops the player outside is then a model or a pane.
    pub fn merge(&mut self, shells: &[Extra], rest: &[Extra]) {
        self.shells = shells.to_vec();
        let stays = |p: &Extra| rest.iter().any(|q| q.model == p.model && q.at == p.at);
        self.fitted.retain(stays);
    }

    /// Hidden walls, each counted once on every floor it reaches.
    pub fn contacts(&self) -> usize {
        self.supports.len()
    }

    pub fn piers(&self) -> usize {
        self.fitted.len() - self.panes
    }

    pub fn pending(&self) -> bool {
        self.checked < self.supports.len()
    }

    pub fn hidden_parts(&self) -> impl Iterator<Item = Extra> + '_ {
        self.supports.iter().map(|s| s.2)
    }

    /// Show every wall this pass has hidden and start over. Safe to repeat.
    pub fn restore(&mut self, mut visible: impl FnMut([u64; 2], bool)) {
        for id in self.hidden.drain(..) {
            visible(id, true);
        }
        self.checked = 0;
    }

    /// One tick, at most BATCH contacts. Always makes progress or fails.
    pub fn step(
        &mut self,
        props: &[Prop],
        now: u64,
        probes: &[Sample],
        mut position: impl FnMut([u64; 2]) -> [f32; 3],
        mut visible: impl FnMut([u64; 2], bool),
        mut contact: impl FnMut([[f32; 3]; 2]) -> Option<([u64; 2], [f32; 3])>,
    ) -> Step {
        let placed = self.fitted.iter().all(|&q| {
            luxe::live(props, now, q)
                .is_some_and(|id| super::super::dist(position(id), q.at) <= 0.005)
        });
        let live = |p: &Extra| luxe::live(props, now, *p);
        let ids: Option<Vec<_>> = if self.shells.is_empty() {
            self.supports.iter().map(|s| live(&s.2)).collect()
        } else {
            let glass = |p: &&Extra| p.role == super::Role::Glass;
            let all = self.shells.iter().chain(self.fitted.iter().filter(glass));
            all.map(live).collect()
        };
        let ids = match ids {
            Some(ids) if placed && (self.hidden.is_empty() || self.hidden == ids) => ids,
            _ => {
                self.restore(visible);
                return Step::Failed;
            }
        };
        if self.hidden.is_empty() && self.shells.is_empty() {
            for &id in &ids {
                visible(id, false);
            }
            self.hidden.clone_from(&ids);
        }
        let end = (self.checked + BATCH).min(self.supports.len());
        let held = (self.checked..end).all(|i| {
            let (level, center, _) = self.supports[i];
            let owners = if self.shells.is_empty() {
                &ids[i..=i]
            } else {
                &ids
            };
            luxe::held(probes, level, center, owners, &mut contact)
        });
        if !held {
            self.restore(visible);
            return Step::Failed;
        }
        self.checked = end;
        if self.pending() {
            Step::More
        } else {
            Step::Passed
        }
    }
}

/// Whether a model is glass, and its loaded box. Furniture is left out on
/// purpose.
pub(super) fn loaded(model: u64) -> Option<(bool, [[f32; 3]; 2])> {
    let is = |name: &str| model == mm3(name);
    let panel = |half: f32| [[-half, -0.10999, -0.0059], [half, 0.105957, 3.59424]];
    Some(
        if let Some(pane) = sheet::Pane::ALL.into_iter().find(|p| is(p.model())) {
            (true, pane.bounds())
        } else if is(sheet::DOOR) {
            (false, sheet::DOOR_BOX)
        } else if is(sheet::POST) {
            (false, sheet::POST_BOX)
        } else if is(finish::MODEL) {
            let raw = [
                [-0.015464, -0.609312, -1.68408],
                [0.029526, 0.916016, 1.26611],
            ];
            (false, raw)
        } else if is(tread::MODEL) {
            let raw = [
                [-0.006959, -0.008274, -0.001404],
                [0.029519, 1.51709, 2.958434],
            ];
            (false, raw)
        } else if let Some(stone) = sheet::Stone::ALL.into_iter().find(|s| is(s.model())) {
            (false, stone.bounds())
        } else if is(jamb::MODEL) {
            let raw = [
                [-0.49707, -0.05806, -0.276367],
                [0.49756, 0.007018, 0.276367],
            ];
            (false, raw)
        } else if is(oak::MODEL) {
            let raw = [
                [-0.220215, -0.16077204, 0.],
                [0.220215, 0.16077204, 0.048132],
            ];
            (false, raw)
        } else if is(floor::MODEL) || is("prefab_am_wall_partition_04a") {
            (false, panel(3.))
        } else if is("prefab_am_wall_partition_03d") || is("prefab_am_wall_partition_03a") {
            (false, panel(2.25))
        } else if is("prefab_am_wall_partition_02a") {
            (false, panel(1.5))
        } else if is("prop_am_wall_partition_01a") {
            (false, panel(0.75))
        } else {
            return ship::loaded(model);
        },
    )
}

/// Box in house metres around a piece as its builder made it.
pub(super) fn bounds(p: &Extra) -> Option<(bool, [[f32; 3]; 2])> {
    if p.tilt == style::ACCENT {
        return None;
    }
    around_pose(&super::explicit(p))
}

/// The same around a piece which already has its explicit pose.
pub(super) fn around_pose(p: &Extra) -> Option<(bool, [[f32; 3]; 2])> {
    let (glass, raw) = loaded(p.model)?;
    let mut out = [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]];
    for i in 0..8 {
        let corner = std::array::from_fn(|j| raw[i >> j & 1][j] * p.scale);
        let q = super::site::turned(corner, p);
        for j in 0..3 {
            let v = q[j] + p.at[j] - ORIGIN[j];
            out[0][j] = out[0][j].min(v);
            out[1][j] = out[1][j].max(v);
        }
    }
    Some((glass, out))
}

/// Part of one storey's wall where glass can actually be seen from straight
/// ahead. Anything opaque in front of a pane, around it, or close behind it
/// counts as wall. `hidden` lists the partitions which were made invisible.
pub(super) fn visible_glass(
    pieces: &[Extra],
    hidden: &[Extra],
    house: Rect,
    side: Side,
    level: usize,
) -> f32 {
    let (across, near, sign) = match side {
        Side::Street => (0, house.min[1], 1.),
        Side::Garden => (0, house.max[1], -1.),
        Side::Left => (1, house.min[0], 1.),
        Side::Right => (1, house.max[0], -1.),
    };
    let base = level as f32 * WALL_HEIGHT;
    let area = [
        [house.min[across], base],
        [house.max[across], base + WALL_HEIGHT],
    ];
    // [along, up] rectangle and the range of depths, growing inwards.
    let mut panes = Vec::new();
    let mut solid = Vec::new();
    for p in pieces.iter().filter(|p| !hidden.contains(p)) {
        let Some((glass, [lo, hi])) = bounds(p) else {
            continue;
        };
        let r = [
            [lo[across].max(area[0][0]), lo[2].max(area[0][1])],
            [hi[across].min(area[1][0]), hi[2].min(area[1][1])],
        ];
        let a = (lo[1 - across] - near) * sign;
        let b = (hi[1 - across] - near) * sign;
        let depth = [a.min(b), a.max(b)];
        if r[0][0] >= r[1][0] || r[0][1] >= r[1][1] || depth[0] > 0.6 {
            continue;
        }
        if !glass {
            solid.push((r, depth));
        } else if (depth[0] + depth[1]).abs() < 0.4 {
            panes.push((r, depth));
        }
    }
    let cuts = |i: usize| {
        let mut v: Vec<f32> = panes
            .iter()
            .chain(&solid)
            .flat_map(|(r, _)| [r[0][i], r[1][i]])
            .collect();
        v.sort_by(f32::total_cmp);
        v.dedup();
        v
    };
    let (us, vs) = (cuts(0), cuts(1));
    let mut seen = 0.;
    for u in us.windows(2) {
        for v in vs.windows(2) {
            let at = [(u[0] + u[1]) * 0.5, (v[0] + v[1]) * 0.5];
            let over = |r: &[[f32; 2]; 2], by: f32| {
                let by = [0., by];
                (0..2).all(|i| r[0][i] - by[i] < at[i] && at[i] < r[1][i] + by[i])
            };
            // Panes run on inside a deck. The joints between the sheets of its
            // edge are no windows.
            const JOINT: f32 = super::envelope::BAND_JOINT * 0.5 + 0.0005;
            if panes.iter().any(|(r, _)| over(r, 0.)) && !solid.iter().any(|(r, _)| over(r, JOINT))
            {
                seen += (u[1] - u[0]) * (v[1] - v[0]);
            }
        }
    }
    seen / ((area[1][0] - area[0][0]) * WALL_HEIGHT)
}

#[cfg(test)]
mod tests {
    use super::super::house::{
        self,
        tests::{GAME, control},
    };
    use super::super::site::Site;
    use super::super::{Check, KEY, Plan, PropState, Shell, Turn, sheet, turn, world};
    use super::*;

    struct Scene {
        shell: Shell,
        front: Front,
        props: Vec<Prop>,
        // By object: hidden from view.
        shown: Vec<bool>,
    }

    impl Scene {
        fn new(plans: &[Plan]) -> Self {
            let h = house::resolve(plans, Default::default(), Site::SURVEY, GAME).unwrap();
            let (mut shell, mut front) = (h.shell, h.front.unwrap());
            // The glass and stone of a house mostly stop the player, so that
            // it may have no hidden wall at all.
            for i in 0..14 {
                let (level, at) = (i % 2, [i as f32, -20.]);
                let middle = [at[0], at[1], level as f32 * WALL_HEIGHT + 1.4];
                let wall = sheet::guard(middle, false, true, 0.3);
                shell.pieces.push(wall);
                shell.probes.push(Sample {
                    at,
                    check: Check::Wall,
                    level,
                    across: Some((1, -0.11)),
                });
                front.support(level, at, wall);
            }
            let props: Vec<_> = shell
                .pieces
                .iter()
                .enumerate()
                .map(|(i, q)| {
                    let mut p = Prop::new(q.model, q.at, q.heading, q.nosnap, None, 900, 0);
                    p.entity = [i as u64 + 1, 8];
                    p.extra = Some(KEY);
                    p.tilt = q.tilt;
                    p.state = PropState::Made;
                    p
                })
                .collect();
            let shown = vec![true; props.len()];
            Self {
                shell,
                front,
                props,
                shown,
            }
        }

        fn support(&self, i: usize) -> usize {
            let q = self.front.supports[i].2;
            self.shell.pieces.iter().position(|p| *p == q).unwrap()
        }

        fn step(&mut self, miss: Option<usize>, moved: Option<usize>) -> (Step, usize) {
            let miss = miss.map(|i| self.support(i));
            let supports: Vec<_> = (0..self.front.supports.len())
                .map(|i| (self.front.supports[i].clone(), self.support(i)))
                .collect();
            let mut rays = 0;
            let Self {
                shell,
                front,
                props,
                shown,
            } = self;
            let pivots: Vec<_> = shell.pieces.iter().map(|p| p.at).collect();
            let step = front.step(
                props,
                100,
                &shell.probes,
                |id| {
                    let i = id[0] as usize - 1;
                    let mut at = pivots[i % pivots.len()];
                    if moved == Some(i) {
                        at[2] += 0.006;
                    }
                    at
                },
                |id, show| shown[id[0] as usize - 1] = show,
                |ray| {
                    rays += 1;
                    let (level, center, i) = supports
                        .iter()
                        .find(|((level, center, _), _)| {
                            shell
                                .probes
                                .iter()
                                .any(|p| p.level == *level && p.at == *center && p.ray() == ray)
                        })
                        .map(|((level, center, _), i)| (*level, *center, *i))?;
                    if miss == Some(i) {
                        return None;
                    }
                    let probe = shell
                        .probes
                        .iter()
                        .find(|p| p.check == Check::Wall && p.level == level && p.at == center)?;
                    let (axis, face) = probe.across.unwrap();
                    let mut at = ray[1];
                    at[axis] += face;
                    Some((props[i].entity, at))
                },
            );
            (step, rays)
        }

        /// Steps until the pass is over. The rays it took.
        fn pass(&mut self) -> usize {
            let mut rays = 0;
            loop {
                let (step, n) = self.step(None, None);
                assert!(n <= BATCH);
                rays += n;
                match step {
                    Step::More => {}
                    Step::Passed => return rays,
                    Step::Failed => panic!("failed after {rays} rays"),
                }
            }
        }

        fn hidden(&self) -> usize {
            self.shown.iter().filter(|s| !**s).count()
        }
    }

    #[test]
    fn supports_are_hidden_together_and_stay_until_restored() {
        let mut s = Scene::new(&control());
        assert!(s.front.pending());
        let n = s.front.contacts();
        assert_eq!(s.pass(), n);
        let walls = s.hidden();
        assert!(walls > 0 && walls <= n);
        assert!((0..n).all(|i| !s.shown[s.support(i)]));
        assert!(!s.front.pending());
        // Leaving and coming back shows the walls, then checks all of them.
        let Scene { front, shown, .. } = &mut s;
        front.restore(|id, show| shown[id[0] as usize - 1] = show);
        front.restore(|_, _| panic!("nothing left to restore"));
        assert!(s.front.pending() && s.hidden() == 0);
        assert_eq!(s.pass(), n);
        assert_eq!(s.hidden(), walls);
    }

    #[test]
    fn a_missed_contact_a_lost_wall_or_a_moved_part_restores_everything() {
        let n = Scene::new(&control()).front.contacts();
        for i in [0, n / 2, n - 1] {
            let mut s = Scene::new(&control());
            let last = loop {
                match s.step(Some(i), None).0 {
                    Step::More => {}
                    last => break last,
                }
            };
            assert_eq!(last, Step::Failed);
            assert!(s.hidden() == 0 && s.front.pending());

            let mut s = Scene::new(&control());
            let lost = s.support(i);
            s.props[lost].state = PropState::Deleted;
            assert_eq!(s.step(None, None), (Step::Failed, 0));
            assert_eq!(s.hidden(), 0);

            // Respawned under another identity after it was hidden.
            let mut s = Scene::new(&control());
            s.pass();
            let changed = s.support(i);
            s.props[changed].entity[1] = 9;
            assert_eq!(s.step(None, None), (Step::Failed, 0));
            assert_eq!(s.hidden(), 0);
        }
        let s = Scene::new(&control());
        let fitted = s.front.fitted.clone();
        for q in &fitted {
            let mut s = Scene::new(&control());
            let i = s.shell.pieces.iter().position(|p| p == q).unwrap();
            assert_eq!(s.step(None, Some(i)), (Step::Failed, 0));
            assert_eq!(s.hidden(), 0);
        }
    }

    #[test]
    fn the_survey_always_ends_and_never_exceeds_a_batch() {
        for total in 1..200 {
            for supports in [0usize, 1, 5, 12, 13, 40] {
                let (mut cursor, mut left, mut ticks) = (0, supports, 0);
                loop {
                    ticks += 1;
                    assert!(ticks <= total / BATCH + supports / BATCH + 4);
                    match turn(cursor, total, left > 0) {
                        Turn::Front => {
                            assert_eq!(cursor, total);
                            left -= left.min(BATCH);
                        }
                        Turn::Survey { end, finish } => {
                            assert!(end - cursor <= BATCH);
                            cursor = end;
                            if finish {
                                assert!(cursor == total && left == 0);
                                break;
                            }
                        }
                    }
                }
            }
        }
    }
}
