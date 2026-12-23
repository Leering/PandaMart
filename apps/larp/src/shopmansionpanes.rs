//! Large panes for one side of a house. A sheet may pass several floors: it
//! runs on inside the deck, behind closed stone and in the ground, where
//! nobody sees it. No game calls here.
use super::sheet::{self, Field, Pane, Stone, Tile};
use super::{Extra, Plan, Role, WALL_HEIGHT, facade, world};
use std::collections::HashMap;

pub(super) type Range = [f32; 2];
/// Along the wall and up.
pub(super) type Area = [Range; 2];

/// Largest scale of a sheet. 5.4 covers the front of the widest plan beside
/// its door.
const MOST: f32 = 5.4;
/// Two sheets beside each other only just meet.
const MEET: f32 = 0.001;
/// A sheet over a doorway and one beside it meet this far from its edge,
/// inside the slab there, which is 25 mm thick or more. Cut at the edge itself,
/// a sheet of two floors came out of the slab on the side of the door.
pub(super) const BEHIND: f32 = 0.012;
/// What a metre of two sheets over each other is worth in panes. They show as
/// a dark stripe (HomeScout 20261222-011037-193).
const STRIPE: f32 = 12.;
/// More openings than this take too long to try all sheets over them. A higher
/// house goes in groups of floors, and if one floor alone has more, its openings
/// are filled one by one.
const CELLS: usize = 20;

/// The openings of one side of a house over all of its floors.
#[derive(Default)]
pub(super) struct Face {
    pub open: Vec<Field>,
    /// Doorways, where no sheet may pass.
    pub doors: Vec<Area>,
    /// What hides the sheets around everything above.
    pub limit: Area,
}

/// Sheets which close some of the openings, and what they cost.
struct Cover {
    cells: u32,
    cost: f32,
    tiles: Vec<(Pane, Tile)>,
}

fn over(a: &Area, b: &Area) -> bool {
    const TOUCH: f32 = MEET * 2.5;
    (0..2).all(|i| a[i][0] < b[i][1] - TOUCH && b[i][0] + TOUCH < a[i][1])
}

fn within(a: &Area, b: &Area) -> bool {
    (0..2).all(|i| a[i][0] > b[i][0] - 0.0001 && a[i][1] < b[i][1] + 0.0001)
}

fn area(f: &Field) -> Area {
    [f.along, f.up]
}

/// The fewest sheets which close every opening.
pub(super) fn cover(face: &Face) -> Vec<(Pane, Tile)> {
    let (cells, runs) = cells(face);
    let mut out = Vec::new();
    for group in groups(&cells) {
        if group.len() > CELLS {
            let open = runs.iter().zip(&face.open);
            let mine = open.filter(|(r, _)| group.contains(&r[0]));
            out.extend(mine.flat_map(|(_, f)| row(*f).1));
        } else {
            out.extend(fewest(face, &cells, &runs, group));
        }
    }
    out
}

/// Whole floors, from the ground up, with no more than `CELLS` openings if one
/// floor has no more. The openings come floor by floor.
fn groups(cells: &[Field]) -> Vec<std::ops::Range<usize>> {
    let mut out: Vec<std::ops::Range<usize>> = Vec::new();
    let mut from = 0;
    for floor in cells.chunk_by(|a, b| a.up == b.up) {
        let to = from + floor.len();
        match out.last_mut() {
            Some(g) if to - g.start <= CELLS => g.end = to,
            _ => out.push(from..to),
        }
        from = to;
    }
    out
}

/// The fewest sheets which close the openings of one group.
fn fewest(
    face: &Face,
    cells: &[Field],
    runs: &[[usize; 2]],
    group: std::ops::Range<usize>,
) -> Vec<(Pane, Tile)> {
    let mine = &cells[group.clone()];
    let mut covers: Vec<Cover> = Vec::new();
    for &[from, to] in runs.iter().filter(|r| group.contains(&r[0])) {
        for i in from..to {
            for j in i..to {
                let f = Field {
                    along: [cells[i].along[0], cells[j].along[1]],
                    past: [
                        cells[i].past[0],
                        cells[j].past[1],
                        cells[i].past[2],
                        cells[i].past[3],
                    ],
                    ..cells[i]
                };
                let (cost, tiles) = row(f);
                if !tiles.is_empty() {
                    covers.push(Cover {
                        cells: (i..=j).fold(0, |m, c| m | 1 << (c - group.start)),
                        cost,
                        tiles,
                    });
                }
            }
        }
    }
    let ends = |of: &dyn Fn(&Field) -> f32| {
        let mut out: Vec<f32> = mine.iter().map(of).collect();
        out.sort_by(f32::total_cmp);
        out.dedup();
        out
    };
    let along = pairs(&ends(&|f| f.along[0]), &ends(&|f| f.along[1]));
    let up = pairs(&ends(&|f| f.up[0]), &ends(&|f| f.up[1]));
    for &a in &along {
        let one = |&u: &Range| single(face, cells, &group, [a, u]);
        covers.extend(up.iter().filter_map(one));
    }
    let mut best = HashMap::new();
    let all = (1u32 << mine.len()) - 1;
    cheapest(all, 0, &covers, &mut best);
    let mut out = Vec::new();
    let mut done = 0;
    while let Some(&(_, Some(i))) = best.get(&done) {
        let c: &Cover = &covers[i];
        out.extend(c.tiles.iter().copied());
        done |= c.cells;
    }
    out
}

fn pairs(low: &[f32], high: &[f32]) -> Vec<Range> {
    let all = low.iter().flat_map(|&a| high.iter().map(move |&b| [a, b]));
    all.filter(|r| r[0] < r[1]).collect()
}

/// The openings, cut beside the doorways of the other floors, with the first
/// and the last piece of each.
fn cells(face: &Face) -> (Vec<Field>, Vec<[usize; 2]>) {
    let mut cells = Vec::new();
    let mut runs = Vec::new();
    for f in &face.open {
        let mut cuts: Vec<f32> = face
            .doors
            .iter()
            .flat_map(|d| [d[0][0] - BEHIND, d[0][1] + BEHIND])
            .filter(|x| f.along[0] + 0.10 < *x && *x < f.along[1] - 0.10)
            .collect();
        cuts.sort_by(f32::total_cmp);
        cuts.dedup();
        let from = cells.len();
        let mut low = (f.along[0], f.past[0]);
        for x in cuts {
            cells.push(Field {
                along: [low.0, x + MEET],
                past: [low.1, 0., f.past[2], f.past[3]],
                ..*f
            });
            low = (x - MEET, 0.);
        }
        cells.push(Field {
            along: [low.0, f.along[1]],
            past: [low.1, f.past[1], f.past[2], f.past[3]],
            ..*f
        });
        runs.push([from, cells.len()]);
    }
    (cells, runs)
}

/// Sheets of one floor side by side over one opening.
fn row(f: Field) -> (f32, Vec<(Pane, Tile)>) {
    let Some((kind, tiles)) = sheet::panes(f) else {
        return (0., Vec::new());
    };
    let twice: f32 = tiles
        .windows(2)
        .map(|t| {
            let [a, b] = [&t[0], &t[1]].map(|t| extent(kind, t)[0]);
            (a[1] - b[0] - 0.003).max(0.)
        })
        .sum();
    let cost = tiles.len() as f32 + twice * STRIPE;
    (cost, tiles.into_iter().map(|t| (kind, t)).collect())
}

/// What a sheet covers.
pub(super) fn extent(kind: Pane, t: &Tile) -> Area {
    let [u, v] = kind.size();
    let [u, v] = if t.upright { [v, u] } else { [u, v] };
    let around = |at: f32, size: f32| [at - size * t.k * 0.5, at + size * t.k * 0.5];
    [around(t.along, u), around(t.up, v)]
}

/// One sheet over `whole` and every opening in it. It may reach past them
/// wherever something hides it, but over no other opening and into no
/// doorway. All of them have to belong to `group`.
fn single(
    face: &Face,
    cells: &[Field],
    group: &std::ops::Range<usize>,
    whole: Area,
) -> Option<Cover> {
    let mut mine = 0;
    // Nor flush with the slab beside a doorway.
    let clear = |[along, up]: Area| [[along[0] - BEHIND, along[1] + BEHIND], up];
    let mut keep: Vec<Area> = face.doors.iter().copied().map(clear).collect();
    for (i, f) in cells.iter().enumerate() {
        if within(&area(f), &whole) && group.contains(&i) {
            mine |= 1 << (i - group.start);
        } else {
            keep.push(area(f));
        }
    }
    if mine == 0 || keep.iter().any(|r| over(r, &whole)) {
        return None;
    }
    let kind = Pane::ALL[0];
    let size = |i: usize| whole[i][1] - whole[i][0];
    let mut best: Option<(f32, Tile)> = None;
    for upright in [false, true] {
        let [u, v] = kind.size();
        let [u, v] = if upright { [v, u] } else { [u, v] };
        let k = (size(0) / u).max(size(1) / v);
        if k > MOST || best.as_ref().is_some_and(|b| b.0 <= k) {
            continue;
        }
        let long = [u * k, v * k];
        // Where its low end may lie, the best place first.
        let places = |i: usize| {
            let ends = [whole[i][1] - long[i], whole[i][0]];
            let mut out = vec![ends[0], (ends[0] + ends[1]) * 0.5, ends[1]];
            out.extend(keep.iter().flat_map(|r| [r[i][1], r[i][0] - long[i]]));
            out.retain(|x| {
                let inside = ends[0] - 0.0001 < *x && *x < ends[1] + 0.0001;
                let [low, high] = face.limit[i];
                inside && *x > low - 0.0001 && *x + long[i] < high + 0.0001
            });
            out
        };
        let mut along = places(0);
        let middle = (whole[0][0] + whole[0][1] - long[0]) * 0.5;
        along.sort_by(|a, b| (a - middle).abs().total_cmp(&(b - middle).abs()));
        // Rather in the ground than in the deck over it.
        let mut up = places(1);
        up.sort_by(f32::total_cmp);
        let found = up.iter().find_map(|&y| {
            along.iter().find_map(|&x| {
                let r = [[x, x + long[0]], [y, y + long[1]]];
                (!keep.iter().any(|q| over(q, &r))).then_some([x, y])
            })
        });
        if let Some([x, y]) = found {
            let tile = Tile {
                along: x + long[0] * 0.5,
                up: y + long[1] * 0.5,
                upright,
                k,
                index: 0,
                order: [[0; 2]; 2],
            };
            best = Some((k, tile));
        }
    }
    best.map(|(k, tile)| Cover {
        cells: mine,
        cost: 1. + k * 0.01,
        tiles: vec![(kind, tile)],
    })
}

/// Cost of closing what is not `done` yet, and the cover which comes first.
fn cheapest(
    all: u32,
    done: u32,
    covers: &[Cover],
    best: &mut HashMap<u32, (f32, Option<usize>)>,
) -> f32 {
    if done == all {
        return 0.;
    }
    if let Some(b) = best.get(&done) {
        return b.0;
    }
    let next = 1 << (!done).trailing_zeros();
    let mut found = (f32::INFINITY, None);
    for (i, c) in covers.iter().enumerate() {
        if c.cells & next != 0 && c.cells & done == 0 {
            let cost = c.cost + cheapest(all, done | c.cells, covers, best);
            if cost < found.0 {
                found = (cost, Some(i));
            }
        }
    }
    best.insert(done, found);
    found.0
}

/// Which way a survey looks at a sheet.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Way {
    /// From the ground outside, or from the terrace.
    Outside,
    Inside,
    /// Down on the floor and up to the ceiling right beside it.
    Floor,
    Ceiling,
}

/// One look of the survey at a sheet of glass.
#[derive(Clone, Copy, Debug)]
pub(super) struct Look {
    pub pane: usize,
    pub way: Way,
    from: [f32; 3],
    to: [f32; 3],
    /// Axis and place of what it has to meet.
    meets: (usize, f32),
}

impl Look {
    pub fn world(&self) -> [[f32; 3]; 2] {
        [world(self.from), world(self.to)]
    }

    /// How far a hit lies from the sheet, the floor or the ceiling.
    fn off(&self, at: [f32; 3]) -> f32 {
        at[self.meets.0] - world([self.meets.1; 3])[self.meets.0]
    }

    /// Whether what it hit is as it should be. Nothing has to stop a look at
    /// a ceiling, but nothing may hang under it. The first solid thing over it
    /// is the sheet of the next floor, 0.1 to 0.3 m higher (HomeScout
    /// 20261222-141748-655).
    fn good(&self, at: Option<[f32; 3]>) -> bool {
        let up = at.map(|at| self.off(at));
        let off = up.map(f32::abs);
        match self.way {
            Way::Outside | Way::Inside => off.is_some_and(|d| d <= SOLID),
            Way::Floor => off.is_some_and(|d| d <= LEVEL),
            Way::Ceiling => up.is_none_or(|d| d >= -LEVEL),
        }
    }
}

/// Farthest the solid face may lie from the visible one, and a floor or a
/// ceiling beside the glass from its height.
const SOLID: f32 = 0.05;
const LEVEL: f32 = 0.03;

/// Looks at every sheet of a house 1.5 m apart, on every floor it passes and
/// only where no stone stands before or behind it.
pub(super) fn looks(plans: &[Plan], pieces: &[Extra], panes: &[Extra]) -> Vec<Look> {
    const APART: f32 = 1.5;
    /// From the glass to the far side of the stone in front of it.
    const NEAR: f32 = 0.35;
    let boxes: Vec<_> = pieces
        .iter()
        .filter(|p| p.role == Role::Finish)
        .filter_map(|p| Some(facade::bounds(p)?.1))
        .collect();
    let plaster = |p: &&Extra| p.model == super::mm3(Stone::Plaster.model());
    let ceilings: Vec<_> = pieces
        .iter()
        .filter(plaster)
        .filter_map(|p| Some(facade::bounds(p)?.1))
        .collect();
    let mut out = Vec::new();
    for (pane, p) in panes.iter().enumerate() {
        let Some((_, [a, b])) = facade::bounds(p) else {
            continue;
        };
        let along = usize::from(b[1] - a[1] > b[0] - a[0]);
        let line = (a[1 - along] + b[1 - along]) * 0.5;
        for (level, plan) in plans.iter().enumerate() {
            let base = level as f32 * WALL_HEIGHT;
            if a[2] > base + 1. || b[2] < base + 2.4 {
                continue;
            }
            // The house lies on the side of its floors.
            let middle = plan.house.center()[1 - along];
            let inward = if line < middle { 1. } else { -1. };
            let n = ((b[along] - a[along]) / APART).ceil().max(1.) as usize;
            for i in 0..n {
                let x = a[along] + (b[along] - a[along]) * (i as f32 + 0.5) / n as f32;
                let point = |out: f32, z: f32| {
                    let mut at = [0., 0., z];
                    at[along] = x;
                    at[1 - along] = line - out * inward;
                    at
                };
                let covered = |z: f32, wide: f32| {
                    boxes.iter().any(|[lo, hi]| {
                        lo[2] < z
                            && z < hi[2]
                            && lo[along] - wide < x
                            && x < hi[along] + wide
                            && lo[1 - along] < line + NEAR
                            && line - NEAR < hi[1 - along]
                    })
                };
                for z in [0.6, 2.2].map(|z| base + z) {
                    if covered(z, 0.05) {
                        continue;
                    }
                    let mut look = |way, from, to| {
                        out.push(Look {
                            pane,
                            way,
                            from: point(from, z),
                            to: point(to, z),
                            meets: (1 - along, line),
                        });
                    };
                    look(Way::Outside, 0.9, -0.5);
                    look(Way::Inside, -0.5, 0.9);
                }
                if covered(base + 1.5, 0.15) {
                    continue;
                }
                let mut look = |way, from, to, z| {
                    out.push(Look {
                        pane,
                        way,
                        from: point(-0.13, from),
                        to: point(-0.13, to),
                        meets: (2, z),
                    });
                };
                look(Way::Floor, base + 0.6, base - 0.4, base + 0.018);
                let [px, py, _] = point(-0.13, 0.);
                let plaster = ceilings.iter().filter(|[lo, hi]| {
                    lo[0] < px && px < hi[0] && lo[1] < py && py < hi[1] && lo[2] > base + 3.
                });
                let under = plaster.map(|b| b[0][2]).fold(f32::INFINITY, f32::min);
                if under < base + WALL_HEIGHT {
                    look(Way::Ceiling, base + 2.6, base + 3.9, under);
                }
            }
        }
    }
    out
}

/// Where a survey stands to shoot at the largest sheet on the street side: the
/// sheet and a place in the drawing before it.
pub(super) struct Target {
    pub pane: usize,
    pub place: [f32; 3],
}

pub(super) fn target(looks: &[Look], sheets: &[Extra]) -> Option<Target> {
    /// From the glass.
    const FAR: f32 = 6.;
    let street = looks.iter().filter(|l| {
        // It looks up the drawing, at the height of a person.
        l.way == Way::Outside && l.meets.0 == 1 && l.to[1] > l.from[1] && l.from[2] < 1.
    });
    let largest = street
        .clone()
        .max_by(|a, b| sheets[a.pane].scale.total_cmp(&sheets[b.pane].scale))?
        .pane;
    let mine: Vec<_> = street.filter(|l| l.pane == largest).collect();
    let [x, _, _] = mine[mine.len() / 2].from;
    Some(Target {
        pane: largest,
        place: [x, mine[0].meets.1 - FAR, 0.],
    })
}

/// What the looks at one house or one sheet found: a line for the log, and
/// whether all is well.
pub(super) fn told(found: &[(Look, Option<[f32; 3]>)]) -> (bool, String) {
    let of = |way: Way| {
        let mine = found.iter().filter(move |f| f.0.way == way);
        let good = mine.clone().filter(|(l, at)| l.good(*at)).count();
        let far = mine
            .clone()
            .filter(|(l, at)| l.good(*at))
            .filter_map(|(l, at)| Some(l.off((*at)?).abs()));
        (good, mine.count(), far.fold(0f32, f32::max))
    };
    let [outside, inside, floor, ceiling] =
        [Way::Outside, Way::Inside, Way::Floor, Way::Ceiling].map(of);
    let good = [outside, inside, floor, ceiling].iter().all(|w| w.0 == w.1);
    let line = format!(
        "stops {} of {} looks from outside and {} of {} from inside, at most {:.3} m from the sheet, floor level at {} of {} points beside it, to {:.3} m, nothing under the ceiling at {} of {}",
        outside.0,
        outside.1,
        inside.0,
        inside.1,
        outside.2.max(inside.2),
        floor.0,
        floor.1,
        floor.2,
        ceiling.0,
        ceiling.1
    );
    (good, line)
}

/// The looks which found something else, for the log.
pub(super) fn amiss(found: &[(Look, Option<[f32; 3]>)]) -> impl Iterator<Item = String> + '_ {
    let bad = found.iter().filter(|(l, at)| !l.good(*at));
    bad.map(|(l, at)| {
        let off = at.map(|at| l.off(at));
        format!(
            "{:?} look at pane {} from {:.2?}: {off:.3?} m off",
            l.way,
            l.pane + 1,
            l.from
        )
    })
}

#[cfg(test)]
mod tests {
    use super::super::site::Site;
    use super::*;

    fn field(along: Range, up: Range) -> Field {
        Field {
            along,
            up,
            past: [0., 0., 0.42, 0.1],
        }
    }

    const LOW: Range = [0.008, 3.455];
    const HIGH: Range = [4.008, 7.515];

    /// Every opening is closed, no doorway is, and nothing shows twice.
    fn sound(face: &Face, tiles: &[(Pane, Tile)]) {
        let laid: Vec<_> = tiles.iter().map(|(p, t)| extent(*p, t)).collect();
        for f in &face.open {
            let steps = ((f.along[1] - f.along[0]) / 0.01) as usize;
            for i in 0..=steps {
                let x = (f.along[0] + i as f32 * 0.01).min(f.along[1]);
                for z in [f.up[0], (f.up[0] + f.up[1]) * 0.5, f.up[1]] {
                    let holds = |r: &&Area| {
                        let at = [x, z];
                        (0..2).all(|i| r[i][0] - 0.0002 <= at[i] && at[i] <= r[i][1] + 0.0002)
                    };
                    let n = laid.iter().filter(holds).count();
                    assert!(n > 0, "open at {x} {z}: {laid:?}");
                }
            }
        }
        for r in &laid {
            // 1 cm behind the face of the slab as well.
            let clear = |[along, up]: Area| [[along[0] - 0.01, along[1] + 0.01], up];
            let mut doors = face.doors.iter().copied().map(clear);
            assert!(!doors.any(|d| over(&d, r)), "{r:?} in a door");
            assert!(within(r, &face.limit), "{r:?}");
        }
    }

    #[test]
    fn a_box_which_hangs_under_the_ceiling_is_found() {
        use super::super::house::{Choices, resolve, tests};
        let choices = Choices::surveyed();
        let h = resolve(&tests::control(), choices, Site::SURVEY, tests::GAME).unwrap();
        let glass = h.shell.pieces.iter().filter(|p| p.role == Role::Glass);
        let glass: Vec<_> = glass.copied().collect();
        let looks = looks(&h.plans, &h.shell.pieces, &glass);
        let up: Vec<_> = looks.iter().filter(|l| l.way == Way::Ceiling).collect();
        assert!(up.len() > 20, "{}", up.len());
        for l in up {
            let hit = |by: f32| Some(world([l.from[0], l.from[1], l.meets.1 + by]));
            // The plaster over the ground floor, or that under the roof.
            let high = l.meets.1.rem_euclid(WALL_HEIGHT);
            assert!((3.50..3.67).contains(&high), "{high}");
            assert!(l.good(None) && l.good(hit(0.28)) && l.good(hit(0.)));
            assert!(!l.good(hit(-0.05)), "{l:?}");
        }
    }

    #[test]
    fn a_wide_front_takes_few_sheets() {
        // The street side of the wide plan: a door in the middle, a slab on
        // edge beside it and one opening over all of it upstairs.
        let face = Face {
            open: vec![
                field([-17., -3.34], LOW),
                field([-0.66, 17.], LOW),
                field([-17., 17.], HIGH),
            ],
            doors: vec![[[-3.28, -0.72], [-0.1, 3.445]]],
            limit: [[-17.02, 17.02], [-14., 7.62]],
        };
        let tiles = cover(&face);
        sound(&face, &tiles);
        // One left of the door, over both floors. Over the door a sheet is at
        // most 4 m high and 4.4 m wide, so the 20.3 m from the door to the
        // right end take five of them, or two and one over both floors with
        // one more below. None lies over another.
        assert!(tiles.len() <= 7, "{tiles:?}");
        let laid: Vec<_> = tiles.iter().map(|(p, t)| extent(*p, t)).collect();
        assert!(laid.iter().any(|r| r[1][1] - r[1][0] > 7.));
    }

    #[test]
    fn one_window_takes_one_sheet_and_a_door_beside_it_stays_open() {
        let face = Face {
            open: vec![field([1., 3.], LOW)],
            doors: vec![[[3.1, 4.5], [-0.1, 3.445]]],
            limit: [[-6., 6.], [-14., 3.6]],
        };
        let tiles = cover(&face);
        sound(&face, &tiles);
        assert_eq!(tiles.len(), 1);
    }
}
