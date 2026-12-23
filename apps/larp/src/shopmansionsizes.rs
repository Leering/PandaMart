//! Keeps the pieces of a house at the size they were planned with, the test
//! house as well as a bought one. See `piecesize`.
use super::super::piecesize::{self, Rules};
use super::super::{Prop, PropState, SET_OBJECT_SCALE, dist, set_site_extras};
use super::{KEY, Trial, mm3};

/// By night a bright ring lay on the roof over these chandeliers, with the shade
/// of the lamp in its middle (HomeScout 20261223-094531-375 and, with the first of
/// them put out, 20261223-114347-974). That light belongs to the model. The mod
/// lights the room from under each of its fixtures, so this one goes out. The
/// semiflush_14a and the pendant dome make no ring.
const THROUGH: [&str; 2] = [
    "prop_am_light_chandelier_semiflush_06a",
    "prop_am_light_chandelier_semiflush_07a",
];
/// Time between two calls in ms. The light comes up later than the piece.
const AGAIN: u64 = 1_000;

fn ours(p: &Prop) -> bool {
    p.extra == Some(KEY)
}

impl Trial {
    /// Once a pass. Returns whether a test still holds the scales back.
    ///
    /// A piece at the wrong size gets its place again. One that
    /// stays wrong goes if it is furniture. Floors, walls, stairs and panes
    /// stay, since a gap is worse.
    ///
    /// # Safety
    /// As `inspect`.
    pub(super) unsafe fn keep_sizes(&mut self, image: usize, props: &[Prop], now: u64) -> bool {
        if self.generation.is_none() || image + SET_OBJECT_SCALE == 0 {
            return false;
        }
        // SAFETY: By contract.
        if unsafe { self.sizes.boxes(image, props, ours, now) } {
            return true;
        }
        if now >= self.dimmed + AGAIN {
            self.dimmed = now;
            let lamps = THROUGH.map(mm3);
            let mine = |p: &&Prop| ours(p) && p.until > now && p.state == PropState::Made;
            for p in props.iter().filter(mine).filter(|p| lamps.contains(&p.model)) {
                // SAFETY: By contract, on a piece of the house which stands.
                unsafe { piecesize::set_glow(image, p, 0.) };
            }
        }
        let near = self.staged.stand().site.floor;
        let far = props.iter().filter(|p| ours(p)).map(|p| dist(p.at, near));
        let staged = &self.staged;
        let rules = Rules {
            name: "house",
            ours,
            near,
            // Physics may have pushed a piece aside.
            reach: far.fold(0., f32::max) + 6.,
            glow: None,
            player: Some(self.player),
            goes: &|p| staged.furniture(p),
        };
        // SAFETY: By contract.
        let wrong = unsafe { self.sizes.check(image, props, &rules, now) };
        if !wrong.is_empty() {
            for i in wrong {
                self.forget(&props[i]);
            }
            set_site_extras(KEY, self.staged.asked());
        }
        if let Some([all, again, wrong]) = self.sizes.tally(props, ours, now) {
            tracing::info!("house sizes: {all} checked, {again} placed again, {wrong} wrong");
        }
        false
    }

    /// The house is complete without a piece that had to go, and so is its
    /// inspection.
    fn forget(&mut self, p: &Prop) {
        let Some(drawn) = self.staged.remove(p) else {
            return;
        };
        self.count -= 1;
        if let Some(s) = &mut self.survey {
            s.count -= 1;
            s.furnishings.retain(|f| f.prop != drawn);
            s.bound_parts.retain(|p| *p != drawn);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::PropState;
    use super::super::super::house::state::Work;
    use super::super::super::piecesize::Pose;
    use super::super::house::tests::{GAME, control};
    use super::super::site::{Site, Staged, Stand};
    use super::super::{Extra, ORIGIN, Role, WALL_HEIGHT, facade, generated, house, preview};
    use super::*;

    const TURNED: Site = Site {
        floor: [812.25, -1440.5, 23.75],
        yaw: 37.,
        street_z: 22.9,
        ..Site::SURVEY
    };

    fn built() -> house::House {
        house::resolve(&control(), house::Choices::surveyed(), Site::SURVEY, GAME).unwrap()
    }

    fn staged(h: &house::House, mirrored: bool) -> Staged {
        let sets = h.shell.furnishings.iter();
        let sets: Vec<Vec<_>> = sets.map(|s| s.iter().map(|f| f.prop).collect()).collect();
        let sets: Vec<_> = sets.iter().map(Vec::as_slice).collect();
        Staged::new(
            Stand {
                site: TURNED,
                mirrored,
            },
            &h.shell.pieces,
            &sets,
        )
    }

    fn made(staged: &Staged) -> Vec<Prop> {
        let prop = |(e, n): (&Extra, u64)| {
            let mut p = Prop::new(e.model, e.at, e.heading, true, None, 900, 0);
            p.dress(e);
            (p.extra, p.state, p.entity) = (Some(KEY), PropState::Made, [n, 5]);
            p
        };
        staged.asked().iter().zip(1..).map(prop).collect()
    }

    #[test]
    fn only_furniture_can_go() {
        // Stairs take the objects of rugs and furniture, so a house of more
        // floors is built without them and once more with them.
        let drawn = generated().into_iter().step_by(6).flat_map(|(_, l)| {
            let plans: Vec<_> = l.iter().filter_map(|l| l.plan().ok()).collect();
            let choices = preview::choices(&l);
            let ways = [true, false].into_iter().take(plans.len().min(2));
            let house = |flat| {
                let c = house::Choices { flat, ..choices };
                house::resolve(&plans, c, Site::SURVEY, GAME).ok()
            };
            ways.filter_map(house).collect::<Vec<_>>()
        });
        let (mut rugs, mut climbed) = (0, 0);
        for h in std::iter::once(built()).chain(drawn) {
            let sets = h.shell.furnishings.iter().flatten();
            let sets: Vec<_> = sets.map(|f| f.prop).collect();
            let stairs = !h.shell.climb.shafts.is_empty();
            climbed += usize::from(stairs);
            for mirrored in [false, true] {
                let staged = staged(&h, mirrored);
                let (mut loose, mut stay) = (0, 0);
                for (p, drawn) in made(&staged).iter().zip(&h.shell.pieces) {
                    let goes = staged.furniture(p);
                    let of_walls = facade::loaded(p.model).is_some();
                    if of_walls || p.role != Role::Plain {
                        assert!(!goes, "{drawn:?}");
                    } else if p.scale != 1. || sets.contains(drawn) {
                        // Of what can lose its size, all the rest may go.
                        assert!(goes, "{drawn:?}");
                        rugs += usize::from(!stairs && !sets.contains(drawn));
                    }
                    loose += usize::from(goes);
                    stay += usize::from(!goes);
                }
                let least = if stairs { 0 } else { 10 };
                assert!(loose >= least && stay > 60, "{loose} go, {stay} stay");
            }
        }
        // The rug of each entrance hall is in no set.
        assert!(rugs > 10 && climbed > 2, "{rugs} {climbed}");
    }

    #[test]
    fn a_removed_piece_is_no_longer_asked_for() {
        let h = built();
        for mirrored in [false, true] {
            let mut staged = staged(&h, mirrored);
            let all = made(&staged);
            assert_eq!(all.len(), h.shell.pieces.len());
            let i = all.iter().position(|p| staged.furniture(p)).unwrap();
            assert_eq!(staged.remove(&all[i]), Some(h.shell.pieces[i]));
            let left = staged.asked();
            assert_eq!(left.len(), all.len() - 1);
            let same = |e: &Extra| (e.model, e.at) == (all[i].model, all[i].at);
            assert!(!left.iter().any(same));
            assert!(!staged.furniture(&all[i]) && staged.remove(&all[i]).is_none());
        }
    }

    /// A bought house with fewer objects than it was made of is made again.
    #[test]
    fn a_house_is_complete_without_the_piece_that_had_to_go() {
        let h = built();
        let staged = staged(&h, false);
        let mut props = made(&staged);
        let mut trial = Trial {
            staged,
            count: props.len(),
            checked_levels: 1,
            ..Trial::default()
        };
        assert!(matches!(trial.progress(&props, 10), Work::Done));
        let i = props
            .iter()
            .position(|p| trial.staged.furniture(p))
            .unwrap();
        let sofa = props.remove(i);
        assert!(matches!(trial.progress(&props, 10), Work::Making(_)));
        trial.forget(&sofa);
        assert!(matches!(trial.progress(&props, 10), Work::Done));
        // It is not taken off twice.
        trial.forget(&sofa);
        assert_eq!(trial.count, props.len());
    }

    /// The house as drawn has boxes along X and Y, so the distance to them is
    /// plain. The turned house has to find the same pieces near the player.
    #[test]
    fn no_piece_under_the_player_is_free_on_a_turned_plot() {
        let h = built();
        let staged = staged(&h, false);
        let props = made(&staged);
        let (mut near, mut decks) = (0, 0);
        for (p, drawn) in props.iter().zip(&h.shell.pieces) {
            let Some((_, raw)) = facade::loaded(p.model) else {
                continue;
            };
            let square = |v: f32| v.rem_euclid(90.) == 0.;
            if ![drawn.tilt, drawn.pitch, drawn.heading]
                .into_iter()
                .all(square)
            {
                continue;
            }
            let Some((_, [lo, hi])) = facade::bounds(drawn) else {
                continue;
            };
            let low = std::array::from_fn(|i| raw[0][i].min(raw[1][i]));
            let high = std::array::from_fn(|i| raw[0][i].max(raw[1][i]));
            let grid = |x: i32| (0..=18).step_by(3).map(move |y| (x, y));
            for (x, y) in (-15..=15).step_by(3).flat_map(grid) {
                for level in 0..2 {
                    let at = [
                        x as f32 + 0.3,
                        y as f32 + 0.2,
                        level as f32 * WALL_HEIGHT + 1.05,
                    ];
                    let gap = |up: f32| {
                        let q = [at[0], at[1], at[2] + up];
                        let off = |i: usize| (lo[i] - q[i]).max(q[i] - hi[i]).max(0.).powi(2);
                        (0..3).map(off).sum::<f32>().sqrt()
                    };
                    let gap = [-1., 0., 0.9].map(gap).into_iter().fold(f32::MAX, f32::min);
                    if (gap - 1.).abs() < 0.02 {
                        continue;
                    }
                    let place = std::array::from_fn(|i| at[i] + ORIGIN[i]);
                    let player = staged.stand().point(place);
                    let touches = Pose::planned(p).touches(player, [low, high], p.scale);
                    assert_eq!(touches, gap < 1., "{drawn:?} {at:?} {gap}");
                    near += usize::from(touches);
                    decks += usize::from(touches && drawn.collision && gap < 0.1);
                }
            }
        }
        assert!(near > 500 && decks > 100, "{near} {decks}");
    }
}
