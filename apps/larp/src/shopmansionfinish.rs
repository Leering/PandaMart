//! Opaque facing over the structural deck, in plan metres. Disable collision
//! and ground snapping. Rotate by [0, -90, heading] degrees so local +X faces up.
use super::floor;

pub const MODEL: &str = "prop_am_bk04_stonepanel_05a_1_517x3m";
// The long face spans one 12.48 m slab with 14.4 mm to spare at each end.
// Seven widths then cover six adjoining slabs with at least 10 mm lap.
pub const SCALE: f32 = 4.24;
// The same stone, twice as large, covers two slab rows with one course.
// Its 24.988 m face has 14 mm to spare at each end of the 24.96 m deck.
// The Motor Gallery floor uses this panel at 8.43.
pub const BROAD: f32 = 8.47;
const LAP: f32 = 0.010;
const LIP: f32 = 0.005;
// The floor planner emits <= 118 slabs. At most 8 house strips, 4 garage
// strips and 2 walkway strips each need less than one tile beyond 7/6.
const MAX_TILES: usize = 160;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tile {
    pub at: [f32; 3],
    pub heading: f32,
}

/// Join adjacent slabs along their shorter dimension in a single course
/// of stone. A missing slab always ends a course, even at a detached garage.
pub fn build(slabs: &[floor::Slab]) -> Option<Vec<Tile>> {
    Some(lay(slabs, None)?.into_iter().map(|(t, _)| t).collect())
}

/// The same floor in the fewest pieces. Two adjoining rows of slabs with the
/// same outline share one course of BROAD stone. Every other row keeps the
/// regular size. Each tile comes with its scale.
///
/// One long edge of every tile has a dark lip, 70 mm wide at this size. The
/// outer tiles turn theirs to the rim of the deck. `walls` are partitions
/// along the tiles, and the tiles between put theirs under one of those
/// where the overlap allows it.
pub fn broad(slabs: &[floor::Slab], walls: &[f32]) -> Option<Vec<(Tile, f32)>> {
    lay(slabs, Some(walls))
}

/// Near edge of each BROAD tile across [lo, hi], and whether its lip is on
/// the near side.
fn arrange([lo, hi]: [f32; 2], count: usize, walls: &[f32], usual: bool) -> Vec<(f32, bool)> {
    const WIDE: f32 = 1.51709 * BROAD;
    const EDGE: f32 = 0.008274 * BROAD;
    // The loaded stone is open along a line 0.416 of its scale from the long
    // edge without the lip. The raw slab shows through, hazard tape and all.
    // Where two such edges meet, lap both lines and 0.17 m more.
    const COVER: f32 = 0.416 * BROAD + 0.17;
    let mut out = vec![(lo, true)];
    for i in 1..count - 1 {
        let left = (count - 1 - i) as f32;
        // Reach the tile before, and let the others reach the far edge.
        let last = out[i - 1].0 + WIDE - LAP;
        let first = hi - WIDE - left * (WIDE - LAP);
        let even = lo + i as f32 * (hi - lo - WIDE) / (count - 1) as f32;
        out.push(
            walls
                .iter()
                .flat_map(|w| [(w - EDGE * 0.5 - WIDE, false), (w + EDGE * 0.5, true)])
                .filter(|(at, _)| (first..=last).contains(at))
                .min_by(|a, b| (a.0 - even).abs().total_cmp(&(b.0 - even).abs()))
                .unwrap_or_else(|| {
                    let mut at = even;
                    if out[i - 1].1 && !usual {
                        at = at.min(out[i - 1].0 + WIDE - COVER);
                    }
                    if usual && i + 2 == count {
                        at = at.max(hi - 2. * WIDE + COVER);
                    }
                    (at.max(first).min(last), usual)
                }),
        );
    }
    out.push((hi - WIDE, false));
    out
}

fn tiles_across(width: f32, tile: f32) -> usize {
    ((width - LAP) / (tile - LAP)).ceil() as usize
}

/// Unbroken runs of slabs across one row, each with the lip at both ends.
fn strips(row: &[super::Rect], short: usize) -> Vec<[f32; 2]> {
    row.chunk_by(|a, b| a.max[short] == b.min[short])
        .map(|s| [s[0].min[short] - LIP, s[s.len() - 1].max[short] + LIP])
        .collect()
}

fn lay(slabs: &[floor::Slab], merge: Option<&[f32]>) -> Option<Vec<(Tile, f32)>> {
    let heading = slabs.first()?.heading;
    let long = match heading {
        0. => 0,
        90. => 1,
        _ => return None,
    };
    let short = 1 - long;
    if slabs.len() > MAX_TILES
        || !slabs.iter().all(|s| {
            let r = s.floor;
            s.heading == heading
                && (r.max[long] - r.min[long] - 6. * floor::GRID_SCALE).abs() < 0.0001
                && (r.max[short] - r.min[short] - 3.6 * floor::GRID_SCALE).abs() < 0.0001
        })
    {
        return None;
    }
    let mut deck: Vec<_> = slabs.iter().map(|s| s.floor).collect();
    deck.sort_unstable_by(|a, b| {
        a.min[long]
            .total_cmp(&b.min[long])
            .then_with(|| a.min[short].total_cmp(&b.min[short]))
    });

    let rows: Vec<_> = deck.chunk_by(|a, b| a.min[long] == b.min[long]).collect();
    if rows
        .windows(2)
        .any(|w| w[1][0].min[long] < w[0][0].max[long])
    {
        return None;
    }
    let mut tiles = Vec::with_capacity((slabs.len() * 2).min(MAX_TILES));
    let mut next = 0;
    // Number the courses, not the rows, so that neighbours always differ.
    for j in 0.. {
        let Some(row) = rows.get(next) else { break };
        let runs = strips(row, short);
        let pair = merge.is_some()
            && rows.get(next + 1).is_some_and(|other| {
                other[0].min[long] == row[0].max[long]
                    && strips(other, short) == runs
                    && runs
                        .iter()
                        .all(|[lo, hi]| tiles_across(hi - lo, 1.51709 * BROAD) >= 2)
            });
        let (scale, end) = if pair {
            (BROAD, rows[next + 1][0].max[long])
        } else {
            (SCALE, row[0].max[long])
        };
        next += 1 + usize::from(pair);
        let width = 1.51709 * scale;
        let axis = (row[0].min[long] + end) * 0.5;
        let mut last_end = f32::NEG_INFINITY;
        for [lo, hi] in runs {
            if lo < last_end {
                return None;
            }
            last_end = hi;
            // Use the fewest tiles, keeping both outer edges pinned. The
            // excess is shared evenly instead of stacking at one joint.
            let count = tiles_across(hi - lo, width);
            if !(2..=MAX_TILES - tiles.len()).contains(&count) {
                return None;
            }
            let step = (hi - lo - width) / (count - 1) as f32;
            // The lip is on local -Y, which is +X or -Y on the deck.
            let usual = long == 0;
            let places = match merge.filter(|_| pair) {
                Some(walls) => arrange([lo, hi], count, walls, usual),
                None => (0..count).map(|i| (lo + i as f32 * step, usual)).collect(),
            };
            for (i, (near, lip)) in places.into_iter().enumerate() {
                let cross = near + width * 0.5;
                let turn = if lip == usual { 1. } else { -1. };
                let k = turn * scale;
                // Measured pivot from shopgallery::tower, rotated back
                // by 90 degrees for slabs whose long side runs along X.
                let (x, y) = if long == 1 {
                    (cross + 0.157471 * k, axis - 0.208985 * k)
                } else {
                    (axis - 0.208985 * k, cross - 0.157471 * k)
                };
                // Four heights separate both seam directions at a corner.
                let face = 0.012 + (2 * (j % 2) + i % 2) as f32 * 0.002;
                let at = [x, y, face - 0.021484 * scale];
                let heading = if lip == usual {
                    heading
                } else {
                    heading + 180.
                };
                tiles.push((Tile { at, heading }, scale));
            }
        }
    }
    Some(tiles)
}

#[cfg(test)]
mod tests {
    use super::super::{Attachment, Design, Drive, Rect, edit::Layout};
    use super::*;

    // Recover the upward face from the native model pivot and rotation.
    fn face(tile: &Tile, k: f32) -> Rect {
        let [x, y, z] = tile.at;
        let top = z + 0.021484 * k;
        assert!((0.0119..0.0181).contains(&top));
        let (sin, cos) = tile.heading.to_radians().sin_cos();
        let mid = [
            x + (0.208985 * cos - 0.157471 * sin) * k,
            y + (0.208985 * sin + 0.157471 * cos) * k,
        ];
        let half = [
            (2.95019 * cos.abs() + 1.51709 * sin.abs()) * k * 0.5,
            (2.95019 * sin.abs() + 1.51709 * cos.abs()) * k * 0.5,
        ];
        Rect {
            min: [mid[0] - half[0], mid[1] - half[1]],
            max: [mid[0] + half[0], mid[1] + half[1]],
        }
    }

    // Test complete intervals, including both endpoints and every seam.
    // Only count faces covering the full length of the target.
    fn covered(target: Rect, by: &[Rect], long: usize) {
        let short = 1 - long;
        let mut spans: Vec<_> = by
            .iter()
            .filter(|r| r.min[long] <= target.min[long] && r.max[long] >= target.max[long])
            .collect();
        spans.sort_by(|a, b| a.min[short].total_cmp(&b.min[short]));
        let mut end = target.min[short];
        for r in spans {
            if r.min[short] <= end {
                end = end.max(r.max[short]);
            }
        }
        assert!(
            end >= target.max[short],
            "uncovered edge at {end} on {target:?}"
        );
    }

    fn check(slabs: &[floor::Slab]) -> usize {
        let regular = inspect(slabs, build(slabs).unwrap().iter().map(|&t| (t, SCALE)));
        // Every deck must also pass with the larger stone, in no more pieces.
        for walls in [&[][..], &[-6., 6., 14.]] {
            let tiles = broad(slabs, walls).unwrap();
            assert!(inspect(slabs, tiles.into_iter()) <= regular);
        }
        regular
    }

    fn inspect(slabs: &[floor::Slab], tiles: impl Iterator<Item = (Tile, f32)>) -> usize {
        let tiles: Vec<_> = tiles.collect();
        assert!(tiles.len() <= MAX_TILES && tiles.len() <= 2 * slabs.len());
        let faces: Vec<_> = tiles.iter().map(|(t, k)| face(t, *k)).collect();
        let long = usize::from(slabs[0].heading == 90.);
        let top = |i: usize| tiles[i].0.at[2] + 0.021484 * tiles[i].1;
        let mut supported = Vec::new();
        for slab in slabs {
            covered(slab.floor, &faces, long);
            // A larger tile rests on two slabs which meet end to end.
            let beyond = slabs.iter().filter(|s| {
                s.floor.min[long] == slab.floor.max[long]
                    && s.floor.min[1 - long] == slab.floor.min[1 - long]
            });
            for rest in std::iter::once(slab).chain(beyond) {
                supported.push(Rect {
                    min: slab.floor.min.map(|v| v - 0.015),
                    max: rest.floor.max.map(|v| v + 0.015),
                });
            }
        }
        for (i, f) in faces.iter().enumerate() {
            covered(*f, &supported, long);
            for (j, g) in faces[..i].iter().enumerate() {
                if (0..2).all(|k| f.max[k] > g.min[k] && g.max[k] > f.min[k]) {
                    assert!((top(i) - top(j)).abs() > 0.0019);
                }
            }
        }
        tiles.len()
    }

    fn multi() -> Vec<floor::Slab> {
        let layout = Layout::blank(28, 18, Design::default().garage);
        floor::build(&layout.plan().unwrap()).unwrap()
    }

    #[test]
    fn adjoining_slabs_share_stone_in_both_orientations() {
        let mut slabs = multi();
        assert_eq!(slabs.len(), 12);
        assert_eq!(slabs[0].heading, 90.);
        assert_eq!(check(&slabs), 14);
        let before = build(&slabs);
        slabs.reverse();
        assert_eq!(before, build(&slabs));
        let wide = floor::build(&Design::default().plan().unwrap()).unwrap();
        assert_eq!(wide[0].heading, 0.);
        assert_eq!(check(&wide), 15);
    }

    #[test]
    fn two_equal_rows_share_one_course_of_the_larger_stone() {
        // 44.938 m needs four leaves of 12.865 m, and 29.962 m needs three.
        let ground = multi();
        let house = Layout::blank(28, 18, Design::default().garage);
        let upper = floor::upper(house.plan().unwrap().house).unwrap();
        for (deck, before, after) in [(&ground, 14, 4), (&upper, 10, 3)] {
            assert_eq!(check(deck), before);
            let tiles = broad(deck, &[]).unwrap();
            assert_eq!(tiles.len(), after);
            assert!(tiles.iter().all(|t| t.1 == BROAD));
        }
        // With one corner slab gone the rows differ, so nothing may merge.
        let mut notched = ground.clone();
        notched.pop();
        check(&notched);
        assert!(broad(&notched, &[]).unwrap().iter().all(|t| t.1 == SCALE));
        // A third row keeps its own course beside the merged pair.
        let mut three = ground.clone();
        let first = ground[0].floor.min[1];
        for s in ground.iter().filter(|s| s.floor.min[1] == first) {
            let mut s = *s;
            for v in [&mut s.floor.min[1], &mut s.floor.max[1], &mut s.at[1]] {
                *v += 12. * floor::GRID_SCALE;
            }
            three.push(s);
        }
        assert_eq!(three.len(), 18);
        assert_eq!(check(&three), 21);
        assert_eq!(broad(&three, &[]).unwrap().len(), 4 + 7);
    }

    // Middle of the dark lip, across the tiles.
    fn lip(tile: &Tile, k: f32) -> f32 {
        let (sin, _) = tile.heading.to_radians().sin_cos();
        tile.at[0] + sin * 0.605186 * k
    }

    #[test]
    fn wide_lips_go_to_the_rim_or_under_a_wall() {
        let ground = multi();
        let house = Layout::blank(28, 18, Design::default().garage);
        let upper = floor::upper(house.plan().unwrap().house).unwrap();
        for (deck, walls, inside) in [
            (&upper, &[-6., 6.][..], 0),
            // From the wall at 14 m to the rim is 14.5 m, more than one leaf,
            // so both inner lips stay where the even spacing puts them.
            (&ground, &[14.][..], 2),
            (&upper, &[][..], 1),
        ] {
            let rim = [
                deck.iter()
                    .map(|s| s.floor.min[0])
                    .fold(f32::INFINITY, f32::min),
                deck.iter()
                    .map(|s| s.floor.max[0])
                    .fold(f32::NEG_INFINITY, f32::max),
            ];
            let open = broad(deck, walls)
                .unwrap()
                .iter()
                .map(|(t, k)| lip(t, *k))
                .filter(|x| {
                    rim.iter().all(|r| (x - r).abs() > 0.05)
                        // A partition is 0.216 m thick, the lip 0.070 m wide.
                        && walls.iter().all(|w| (x - w).abs() > 0.06)
                })
                .count();
            assert_eq!(open, inside);
        }
    }

    // The open line of each tile, across the tiles.
    fn slit(tile: &Tile, k: f32) -> f32 {
        let (sin, _) = tile.heading.to_radians().sin_cos();
        tile.at[0] - sin * 0.501 * k
    }

    #[test]
    fn stone_covers_both_open_lines_where_two_plain_edges_meet() {
        for width in [20, 24, 28, 32, 40, 52] {
            let plan = Layout::blank(width, 18, Design::default().garage)
                .plan()
                .unwrap();
            let tiles = broad(&floor::build(&plan).unwrap(), &[]).unwrap();
            let mut row: Vec<_> = tiles.iter().filter(|t| t.1 == BROAD).collect();
            row.sort_by(|a, b| face(&a.0, a.1).min[0].total_cmp(&face(&b.0, b.1).min[0]));
            let mut met = 0;
            for w in row.windows(2) {
                let [a, b] = [w[0], w[1]].map(|(t, k)| (face(t, *k), lip(t, *k), slit(t, *k)));
                let plain = |f: &Rect, lip: f32, edge: f32| {
                    (lip - edge).abs() > (f.max[0] - f.min[0]) * 0.5
                };
                if plain(&a.0, a.1, a.0.max[0]) && plain(&b.0, b.1, b.0.min[0]) {
                    // A house of other widths may have less stone to spare.
                    let spare = a.0.max[0] - b.0.min[0];
                    if spare > 3.69 {
                        assert!(a.2 > b.0.min[0] + 0.1 && b.2 < a.0.max[0] - 0.1);
                        met += 1;
                    }
                }
            }
            if width == 28 {
                assert_eq!(met, 1);
            }
        }
    }

    #[test]
    fn no_stone_bridges_a_missing_slab_or_detached_corners() {
        let s = multi();
        assert_eq!(check(&[s[0], s[4], s[1], s[5]]), 8);
        check(&floor::build(&Design::guest_wing().plan().unwrap()).unwrap());
        for drive in [Drive::Front, Drive::OuterSide] {
            let mut layout = Layout::blank(80, 80, Design::default().garage);
            layout.garage.attachment = Attachment::Detached;
            layout.garage.drive = drive;
            layout.garage.bays = 8;
            layout.garage.depth_m = 16;
            layout.garage_y = if drive == Drive::Front { 2. } else { 78. };
            check(&floor::build(&layout.plan().unwrap()).unwrap());
        }
    }

    #[test]
    fn malformed_or_overlapping_slabs_do_not_produce_a_partial_finish() {
        let a = multi()[0];
        assert!(build(&[]).is_none());
        assert!(build(&[a, a]).is_none());
        assert!(build(&[a; MAX_TILES + 1]).is_none());
        let mut b = a;
        b.heading = 0.;
        assert!(build(&[b]).is_none());
        b = a;
        b.floor.max[1] = f32::NAN;
        assert!(build(&[b]).is_none());
    }
}
