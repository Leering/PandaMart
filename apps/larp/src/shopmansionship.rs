//! Stairs out of one model with real steps, off the bridge of a ship. It is
//! three steps too low for a storey, so three of the stone of the floor go
//! under its foot. Its steel beam was the edge of the deck around it and lies
//! in the floor here. Glass stands beside the steps where a loose hand rail
//! hangs, and walnut covers the white sides and the grey underside. The model
//! ends in one plane a little over the upper floor, with its rail and three
//! posts cut open there, and stone of the floor lies on them.
//!
//! The model was measured in HomeScout 20261222-015655-269 on the photographs
//! of both mirror images, and with rays in 20261222-043925-343. There 17 of 17
//! treads carried in its natural size. At 1.055 of it their solid parts lay up
//! to 15 cm off, with steps of 3 to 27 cm, because a model of many such parts
//! moves some of them by the scale twice. So these stairs only ever stand in
//! their natural size.
use super::super::mansionplan::stair::Check;
use super::climb::Contact;
use super::sheet::{self, Look, Stone};
use super::{Extra, ORIGIN, Role, WALL_HEIGHT, mm3, site, well};

type Box3 = [[f32; 3]; 2];

/// The rail stands on the low side of its own X, or on the high side. Only the
/// first one ever stands in the world: the beam in the floor of the second one
/// lies 4 cm higher and came out of the marble (HomeScout
/// 20261222-085617-390).
pub(super) const MODELS: [&str; 2] = [
    "prefab_am_bridge_int_stairs_02a",
    "prefab_am_bridge_int_stairs_02b",
];
const LOADED: Box3 = [[-1.0415, -0.1636, 0.], [0.7993, 3.6499, 3.4541]];
/// Noses of the model as a foot meets them, from the lowest one. It climbs
/// towards its +Y.
pub(super) const TREADS: usize = 17;
const NOSE: [f32; 2] = [-0.015, 0.192];
const GOING: f32 = 0.2;
const RISE: f32 = 0.189;
/// The last nose of all is the edge of the floor above, at this Y of its own.
/// The steel under it and the beam around the opening are as high as `DECK`.
const HEAD: f32 = 3.36;
const DECK: f32 = 3.405;
/// So far its box ends over the steel at its head, because of the posts there.
#[cfg(test)]
pub(super) const OVER: f32 = LOADED[1][2] - DECK;
/// Half the width of its treads.
#[cfg(test)]
const WIDE: f32 = 0.77;
/// The outside of its two sides, under the rail and across from it.
const SIDES: [f32; 2] = [0.835, 0.80];
/// Its hand rails, as lines from the foot to the head.
pub(super) const RAIL: [[f32; 3]; 2] = [[-0.836, -0.118, 1.021], [-0.836, 2.284, 3.449]];

/// Models of the flight with a collision of their own.
pub(super) const SOLID: [&str; 4] = [MODELS[0], MODELS[1], LONG, SHORT];
/// Half the thickness of a rail.
const TUBE: f32 = 0.02;

/// Walnut, polished towards -Y, on its pivot at the low edge.
const PANEL: &str = "prop_am_bk04_wood_03a";
const PANEL_BOX: Box3 = [[-1., -0.0063, 0.], [0., 0.02, 2.9502]];
/// Brown board, its good side towards -X.
const BOARD: &str = "prop_am_tilable_wood_01b";
const BOARD_BOX: Box3 = [[0., -1.5, 0.], [0.0361, 1.5, 0.2505]];
/// Panes which stop a player by themselves.
const LONG: &str = "am_ext_glass_vi_07b_mansion_01_pane_03";
pub(super) const LONG_BOX: Box3 = [[-1.0479, -0.005, -0.001], [1.0479, 0.0054, 0.8521]];
const SHORT: &str = "am_ext_glass_vi_07b_mansion_01_pane_00";
const SHORT_BOX: Box3 = [[-0.8105, -0.005, -0.001], [0.8105, 0.0051, 0.8521]];

/// The steel ends 13 mm below the face of the stone, which comes to 9 mm for
/// the lowest leaf of a floor.
const BASE: f32 = 0.6;
/// Noses and tops of the steps of stone, from the lowest. Every rise of a
/// storey is 0.19 to 0.20 m, and the boards run on beside these to the floor.
pub(super) const STEPS: [[f32; 2]; 3] = [[4.005, 0.198], [3.795, 0.396], [3.585, 0.594]];
/// Scale of a leaf which is as long as a step is wide, between the boards.
const STEP: f32 = 0.5628;
/// The riser stands this far behind the edge of its tread.
const LEDGE: f32 = 0.012;
/// Hip of a player over the steps.
const HIP: f32 = 0.85;
/// Glass on the floor above, over its deck.
pub(super) const GUARD: f32 = 1.10;
/// The panes stand in the floor beside the finished edge.
pub(super) const PANE: f32 = 0.975;
/// Scale of the slab on the cut posts, and where it begins before the head.
/// The rail ends 1.08 m from there, and the slab a little further on.
const CAP: f32 = 0.46;
const CAP_FROM: f32 = -0.10;

/// Order of the pieces of a flight.
const MODEL: usize = 0;
const FIRST: usize = 1;
const BESIDE: usize = FIRST + 2 * STEPS.len();
const GUARDS: usize = BESIDE + 1;

/// Loaded boxes of the pieces only these stairs use, and whether they are
/// glass.
pub(super) fn loaded(model: u64) -> Option<(bool, Box3)> {
    let is = |name: &str| model == mm3(name);
    let [[a, b, c], [d, e, f]] = LOADED;
    Some(if is(MODELS[0]) {
        (false, LOADED)
    } else if is(MODELS[1]) {
        (false, [[-d, b, c], [-a, e, f]])
    } else if is(PANEL) {
        (false, PANEL_BOX)
    } else if is(BOARD) {
        (false, BOARD_BOX)
    } else if is(LONG) {
        (true, LONG_BOX)
    } else if is(SHORT) {
        (true, SHORT_BOX)
    } else {
        return None;
    })
}

/// A piece in a house which is built mirrored. The stairs are made for both
/// hands, and a board turns end for end so that its good side stays outside.
/// None for whatever `site` knows how to turn.
pub(super) fn mirrored(p: &Extra) -> Option<Extra> {
    if let Some(i) = MODELS.iter().position(|m| p.model == mm3(m)) {
        return Some(Extra {
            model: mm3(MODELS[1 - i]),
            heading: -p.heading,
            ..*p
        });
    }
    (p.model == mm3(BOARD)).then_some(Extra {
        heading: 180. - p.heading,
        tilt: -p.tilt,
        ..*p
    })
}

/// From the model's own Y and Z to the frame of the flight.
fn placed([y, z]: [f32; 2]) -> [f32; 2] {
    [from_head(y), BASE + z]
}

/// Distance of a point of the model from the head of its flight.
pub(super) fn from_head(y: f32) -> f32 {
    HEAD - y
}

/// Height of a point of the model over the deck at its head.
pub(super) fn over_floor(z: f32) -> f32 {
    BASE + z - WALL_HEIGHT
}

/// Slope through the noses.
pub(super) fn slope() -> f32 {
    RISE.atan2(GOING)
}

/// Height of the line through the noses.
pub(super) fn height(v: f32) -> f32 {
    let [nose, top] = placed(NOSE);
    top + (nose - v) * RISE / GOING
}

/// One nose of the model in its own Y and Z, from the lowest.
pub(super) fn nose(i: usize) -> [f32; 2] {
    let n = i as f32;
    [NOSE[0] + n * GOING, NOSE[1] + n * RISE]
}

/// Nose and top of every step below the floor above, from the lowest.
pub(super) fn steps() -> impl Iterator<Item = [f32; 2]> {
    let model = (0..TREADS).map(|i| placed(nose(i)));
    STEPS.into_iter().chain(model)
}

/// Move a piece so that the point `inner` of its model lies at `at`.
fn pinned(mut p: Extra, inner: [f32; 3], at: [f32; 3]) -> Extra {
    let off = site::turned(inner.map(|v| v * p.scale), &p);
    p.at = std::array::from_fn(|i| at[i] - off[i]);
    p
}

fn piece(name: &str, [tilt, pitch, heading]: [f32; 3], scale: f32, role: Role) -> Extra {
    Extra {
        model: mm3(name),
        at: [0.; 3],
        heading,
        nosnap: true,
        tilt,
        pitch,
        scale,
        collision: role != Role::Finish,
        role,
    }
}

/// A point `along` the line through the noses from the lowest one of the
/// model, and `off` square to it.
pub(super) fn on_slope(along: f32, off: f32) -> [f32; 2] {
    let (sin, cos) = slope().sin_cos();
    let [nose, top] = placed(NOSE);
    let v = nose - along * cos + off * sin;
    [v, top + along * sin + off * cos]
}

/// How far from the lowest nose of the model such a point is `v` from the
/// head, or `z` over the lower floor.
pub(super) fn along_to(v: f32, off: f32) -> f32 {
    let (sin, cos) = slope().sin_cos();
    (placed(NOSE)[0] - v + off * sin) / cos
}

pub(super) fn along_up(z: f32, off: f32) -> f32 {
    let (sin, cos) = slope().sin_cos();
    (z - placed(NOSE)[1] - off * cos) / sin
}

/// The outside of a flight on one side of it.
fn side(rail: f32, out: f32) -> f32 {
    out * SIDES[usize::from(out != rail)]
}

/// The middle between both sides.
fn middle(rail: f32) -> f32 {
    (side(rail, 1.) + side(rail, -1.)) * 0.5
}

/// A leaf from the world to the frame of the flight.
fn home(p: Extra) -> Extra {
    Extra {
        at: std::array::from_fn(|i| p.at[i] - ORIGIN[i]),
        ..p
    }
}

/// Stone of the floor on the three posts and the rail, which the model cuts
/// off open in the plane of its highest point. It reaches from the steps to
/// the glass and hides the open end of the side as well (HomeScout
/// 20261222-110603-675). Nobody can step on it, and it stops nobody.
fn cap(rail: f32, stone: Stone) -> Extra {
    let slim = well::slim(stone);
    let [broad, long] = slim.size().map(|s| s * CAP);
    let outer = PANE - 0.01;
    let top = BASE + LOADED[1][2] + 0.0015 + slim.deep() * CAP;
    let at = [rail * (outer - broad * 0.5), CAP_FROM + long * 0.5, top];
    home(sheet::leaf(slim, at, Look::Up, false, CAP))
}

/// A step of the stone of the floor, its tread and its riser. Both leaves
/// carry a player.
fn step(rail: f32, [nose, top]: [f32; 2], stone: Stone) -> [Extra; 2] {
    let home = |p: Extra| Extra {
        collision: true,
        ..home(p)
    };
    let u = middle(rail);
    let deep = stone.size()[0] * STEP;
    let at = [u, nose - deep * 0.5, top];
    let mut tread = home(sheet::leaf(stone, at, Look::Up, true, STEP));
    // Marble has a dark line along one edge, which goes to the back.
    tread.heading = (tread.heading + 180.).rem_euclid(360.);
    for i in 0..2 {
        tread.at[i] = 2. * at[i] - tread.at[i];
    }
    let slim = well::slim(stone);
    let high = slim.size()[0] * STEP;
    let under = top - stone.deep() * STEP + 0.002;
    let at = [u, nose - LEDGE, under - high * 0.5];
    let riser = home(sheet::leaf(slim, at, Look::Side(90.), true, STEP));
    [tread, riser]
}

/// One flight in its own frame. `rail` is the side of the model's own rail, 1
/// towards the larger `u`. The other side gets a sheet of glass. `stone` is
/// that of the floors.
pub(super) fn flight(rail: f32, stone: Stone) -> Vec<Extra> {
    let mut out = Vec::new();
    let model = MODELS[usize::from(rail < 0.)];
    let mut p = piece(model, [0., 0., 180.], 1., Role::Finish);
    p.at = [0., HEAD, BASE];
    p.collision = true;
    out.push(p);
    out.extend(STEPS.into_iter().flat_map(|s| step(rail, s, stone)));
    // Glass beside the steps, its foot in the board.
    let u = side(rail, -rail) - rail * 0.035;
    out.push(raked(u, 0.11, -0.35, 1.8));
    out.extend(guards());
    out.extend(boards(rail));
    out.push(underside(rail));
    out.push(cap(rail, stone));
    out
}

/// A pane along the slope from its lower corner at the foot, see `on_slope`.
pub(super) fn raked(u: f32, along: f32, off: f32, scale: f32) -> Extra {
    let [lo, hi] = LONG_BOX;
    let p = piece(LONG, [0., slope().to_degrees(), 90.], scale, Role::Glass);
    let [v, z] = on_slope(along, off);
    pinned(p, [hi[0], 0., lo[2]], [u, v, z])
}

/// Walnut over the grey underside of a flight.
fn underside(rail: f32) -> Extra {
    let angle = slope().to_degrees();
    // From inside the floor above, where it also hides the edge of the
    // opening, down to the lower floor.
    let [lo, hi] = PANEL_BOX;
    let p = piece(PANEL, [90. - angle, 0., 0.], 1.77, Role::Finish);
    let head = [(lo[0] + hi[0]) * 0.5, hi[1], hi[2]];
    let off = -0.415;
    let [v, z] = on_slope(along_up(3.62, off), off);
    pinned(p, head, [middle(rail), v, z])
}

/// Walnut on the outside of both sides, its upper edge along the noses from
/// the edge of the floor above into the lower floor. It also closes the sides
/// of the steps of stone.
fn boards(rail: f32) -> [Extra; 2] {
    let angle = slope().to_degrees();
    [-1., 1.].map(|out_side| {
        let [lo, hi] = BOARD_BOX;
        let turned = out_side > 0.;
        let turn = if turned {
            [angle, 0., 180.]
        } else {
            [-angle, 0., 0.]
        };
        let p = piece(BOARD, turn, 1.95, Role::Finish);
        let upper = 0.02;
        let [v, z] = on_slope(along_to(0.02, upper), upper);
        let end = if turned { hi[1] } else { lo[1] };
        pinned(p, [hi[0], end, hi[2]], [side(rail, out_side), v, z])
    })
}

/// Far end of the opening, where a pane stands.
pub(super) fn far() -> f32 {
    well::cut(super::super::mansionplan::shaft::Make::Ship).far + 0.015
}

/// Glass on both sides and at the far end of the opening.
pub(super) fn guards() -> Vec<Extra> {
    let top = WALL_HEIGHT + GUARD;
    let mut out = Vec::new();
    for side in [-1., 1.] {
        let p = piece(LONG, [0., 0., 90.], 1.30, Role::Glass);
        let [lo, hi] = LONG_BOX;
        // Turned a quarter, its low X end is at the head.
        out.push(pinned(p, [lo[0], 0., hi[2]], [side * PANE, -0.03, top]));
    }
    let p = piece(SHORT, [0.; 3], 1.285, Role::Glass);
    let hi = SHORT_BOX[1];
    out.push(pinned(p, [0., 0., hi[2]], [0., far(), top]));
    out
}

/// Where rays have to meet these pieces: every step, the glass and the rail.
pub(super) fn contacts(rail: f32) -> Vec<Contact> {
    let mut out = Vec::new();
    for (i, [nose, top]) in steps().enumerate() {
        let owner = if i < STEPS.len() {
            FIRST + 2 * i
        } else {
            MODEL
        };
        for u in [-0.45, 0.45] {
            let v = nose - GOING * 0.45;
            out.push(Contact {
                check: Check::Ramp,
                from: [u, v, top + 0.5],
                to: [u, v, top - 0.3],
                owner,
                expected: [u, v, top],
            });
        }
    }
    let mut guard = |from: [f32; 3], to: [f32; 3], owner, expected| {
        out.push(Contact {
            check: Check::Guard,
            from,
            to,
            owner,
            expected,
        });
    };
    let z = WALL_HEIGHT + 0.6;
    for (i, side) in [-1., 1.].into_iter().enumerate() {
        for v in [0.3, 1.5, 2.5] {
            // From outside of the rail. Its solid part goes on up past the
            // floor above, where a ray from the middle met it before the
            // glass (HomeScout 20261222-043925-343).
            let face = [side * (PANE - 0.007), v, z];
            let from = [side * (PANE - 0.055), v, z];
            guard(from, [side * (PANE + 0.1), v, z], GUARDS + i, face);
        }
    }
    let far = far();
    for u in [-0.5, 0.5] {
        let face = [u, far - 0.007, z];
        guard([u, 2.1, z], [u, far + 0.1, z], GUARDS + 2, face);
    }
    for v in [1.6, 2.4, 3.2] {
        let z = height(v) + 0.5;
        let glass = side(rail, -rail).abs() + 0.026;
        let face = [-rail * glass, v, z];
        guard([0., v, z], [-rail * (glass + 0.1), v, z], BESIDE, face);
        // The tube on top of the model's own rail.
        let [a, b] = RAIL;
        let y = HEAD - v;
        let [_, z] = placed([y, a[2] + (y - a[1]) * (b[2] - a[2]) / (b[1] - a[1])]);
        let tube = -a[0] - TUBE;
        // Its solid part is a plate from the steps up to 2 cm over the middle
        // of the tube at the foot and 5 cm under it at the head. A ray at the
        // middle passed over it (HomeScout 20261222-085617-390). The other one
        // is at the hip of whoever walks there.
        for z in [z - 0.10, height(v) + HIP] {
            guard(
                [0., v, z],
                [rail * (tube + 0.1), v, z],
                MODEL,
                [rail * tube, v, z],
            );
        }
    }
    out
}

/// Height between the highest step under the floor above and that floor, if
/// this ends at `end` and hangs `under` its deck.
pub(super) fn headroom(end: f32, under: f32) -> f32 {
    let below = steps().filter(|s| s[0] > end).map(|s| s[1]);
    WALL_HEIGHT + under - below.fold(0., f32::max)
}

/// What the model is made of, for the tests of a whole house.
#[cfg(test)]
pub(super) fn parts(model: u64) -> Option<Vec<Box3>> {
    let i = MODELS.iter().position(|m| model == mm3(m))?;
    let mut out = Vec::new();
    for n in 0..TREADS {
        let [y, z] = nose(n);
        let back = if n + 1 == TREADS {
            HEAD
        } else {
            y + GOING + 0.02
        };
        out.push([[-WIDE, y, z - RISE], [WIDE, back, z]]);
        // Its sides stand 0.12 m over the treads.
        for [x, to] in [[-SIDES[0], -WIDE], [WIDE, SIDES[1]]] {
            out.push([[x, y, z - RISE], [to, back, z + 0.12]]);
        }
        // Posts and wires stop a player like a wall.
        let [a, b] = RAIL;
        let end = (y + GOING).min(b[1]);
        let tube = a[2] + (end - a[1]) * (b[2] - a[2]) / (b[1] - a[1]);
        if y < end {
            let x = [a[0] - TUBE, a[0] + TUBE];
            out.push([[x[0], y, z], [x[1], end, tube + TUBE]]);
        }
    }
    // The ring around an opening in the deck it was made for.
    out.push([[-0.98, 0.58, 3.2], [0.7993, 0.71, DECK]]);
    out.push([[-1.0415, 0.58, 3.2], [-0.94, 3.6499, DECK]]);
    out.push([[-0.98, HEAD, 3.2], [0.7993, 3.41, DECK]]);
    if i == 1 {
        for [lo, hi] in &mut out {
            (lo[0], hi[0]) = (-hi[0], -lo[0]);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stairs_keep_their_natural_size_and_even_steps() {
        for rail in [-1., 1.] {
            for stone in [Stone::Pale, Stone::Grey] {
                let all = flight(rail, stone);
                let steel = |p: &&Extra| MODELS.iter().any(|m| p.model == mm3(m));
                let steel: Vec<_> = all.iter().filter(steel).collect();
                assert_eq!(steel.len(), 1);
                assert_eq!(steel[0].scale, 1.);
                assert_eq!(all.len(), GUARDS + 7);
            }
        }
        // From the face of the stone below to that of the one above.
        let mut tops: Vec<_> = steps().map(|s| s[1]).collect();
        tops.push(WALL_HEIGHT + well::FACE);
        let mut last = well::FACE;
        for z in tops {
            let rise = z - last;
            assert!((0.18..0.205).contains(&rise), "{rise}");
            last = z;
        }
        // Steel never comes out of the stone.
        assert!(over_floor(DECK) < well::FACE - well::DEEP);
    }

    #[test]
    fn walnut_closes_the_sides_of_a_flight_down_to_the_floor() {
        for rail in [-1., 1.] {
            let (under, [left, right]) = (underside(rail), boards(rail));
            let bounds = |p: &Extra| {
                let p = Extra {
                    at: super::super::world(p.at),
                    ..*p
                };
                super::super::facade::around_pose(&p).unwrap().1
            };
            let [lo, hi] = bounds(&under);
            assert!((-0.05..0.05).contains(&lo[2]) && (3.6..3.75).contains(&hi[2]));
            for (b, out) in [(left, -1.), (right, 1.)] {
                let [lo, hi] = bounds(&b);
                // Into both floors, and through neither.
                assert!((-0.42..-0.2).contains(&lo[2]) && (3.9..4.01).contains(&hi[2]));
                let edges = [lo[0], hi[0]].map(|u| u * out);
                let inner = side(rail, out) * out;
                assert!((edges[0].min(edges[1]) - inner).abs() < 0.001);
                // The edge of the underside ends in it.
                let [a, z] = bounds(&under).map(|p| p[0] * out);
                assert!(a.max(z) > inner + 0.01 && a.max(z) < edges[0].max(edges[1]));
                // It hides the ends of the steps.
                for p in &flight(rail, Stone::Grey)[FIRST..BESIDE] {
                    let [a, z] = bounds(p).map(|p| p[0] * out);
                    assert!(a.max(z) > inner && a.max(z) < edges[0].max(edges[1]));
                }
            }
        }
    }

    #[test]
    fn stone_covers_what_the_model_cuts_open_at_the_head() {
        for rail in [-1., 1.] {
            for stone in [Stone::Pale, Stone::Grey] {
                let p = flight(rail, stone).pop().unwrap();
                assert!(!p.collision);
                let p = Extra {
                    at: super::super::world(p.at),
                    ..p
                };
                let [lo, hi] = super::super::facade::around_pose(&p).unwrap().1;
                // On the highest point of the steel, 4.0541 m.
                assert!((4.0545..4.0565).contains(&lo[2]) && hi[2] < 4.07, "{lo:?}");
                // From the steps, which are 0.77 m wide on each side, past the
                // posts at 0.836 m to the glass at 0.968 m.
                let mut u = [lo[0] * rail, hi[0] * rail];
                u.sort_by(f32::total_cmp);
                assert!((0.72..0.76).contains(&u[0]) && (0.95..0.968).contains(&u[1]));
                // From the open side at the head past the end of the rail.
                assert!(
                    lo[1] < -0.05 && (1.1..1.3).contains(&hi[1]),
                    "{lo:?} {hi:?}"
                );
            }
        }
    }

    #[test]
    fn a_step_of_stone_lies_where_a_foot_expects_it() {
        for stone in [Stone::Pale, Stone::Grey] {
            let all = flight(1., stone);
            for (i, [nose, top]) in STEPS.into_iter().enumerate() {
                let bounds = |p: &Extra| {
                    let p = Extra {
                        at: super::super::world(p.at),
                        ..*p
                    };
                    super::super::facade::around_pose(&p).unwrap().1
                };
                let [_, hi] = bounds(&all[FIRST + 2 * i]);
                assert!((hi[1] - nose).abs() < 0.002 && (hi[2] - top).abs() < 0.002);
                // The riser meets the tread and goes into what is under it.
                let [lo, hi] = bounds(&all[FIRST + 2 * i + 1]);
                let below = if i == 0 { 0. } else { STEPS[i - 1][1] };
                assert!(hi[1] < nose && nose - hi[1] < 0.02);
                assert!(hi[2] < top && hi[2] > top - 0.012 && lo[2] < below - 0.02);
            }
        }
    }
}
