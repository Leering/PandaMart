//! The solid parts of a flight of stairs for the model of a whole house, as
//! boxes. A foot meets the same noses at the same heights as on the pieces of
//! `ship`, which game runs have proven, so one climbs as before. Everything
//! else is made to measure: walnut steps with a light edge, a slim string on
//! both sides, a rail on the glass and a lining in the opening. The glass stays
//! a piece of its own.
//!
//! Only `Make::Ship` has such a form. Lengths are laid out as in `ship`: `u`
//! across the flight, `v` from its head towards its foot, and what is tilted
//! as `along` the line through the noses and `off` square to it.
use super::super::mansionplan::{Rect, shaft::Shaft};
use super::super::onemodel::mesh::{Look, SQUARE, Skin, Solid};
use super::{Extra, WALL_HEIGHT, ship, well};

/// Half the width of the steps, 1 cm into the strings.
const HALF: f32 = 0.78;
/// Both strings, from the steps to the outside.
const STRING: [f32; 2] = [0.77, 0.87];
/// Their upper and lower edge. The steps reach 0.308 m under the noses.
const UPPER: f32 = 0.02;
const LOWER: f32 = -0.32;
/// The underside between them.
const BELOW: [f32; 2] = [-0.31, -0.29];
/// How deep and how high the light edge of a step is.
const EDGE: [f32; 2] = [0.035, 0.03];
/// A step goes this far into the one below. With less, the model gets a box
/// more between any two of them.
const LAP: f32 = 0.01;
/// The riser stands this far behind the edge.
const LEDGE: f32 = 0.012;
/// The middle of the glass beside the steps, and of the rail on it.
const GLASS: f32 = 0.835;
/// The rail over the noses, square to the slope. Its top is 0.95 m over them
/// for whoever stands on a step.
const RAIL: [f32; 2] = [0.6503, 0.6903];
/// Half as wide as the rail and its posts.
const SLIM: f32 = 0.025;
/// The post at the foot, on the end of the string.
const POST: f32 = 4.185;
/// The hole in the floor and in the ceiling. The light edge of the floor goes
/// on from its near end to the last nose of all.
const HOLE: [[f32; 2]; 2] = [[-0.96, 0.96], [-EDGE[0], 2.66]];
/// The lining reaches this far into the floor and stands this far out of it.
const INTO: f32 = 0.01;
const OUT: f32 = 0.004;
/// Its face, from the middle and from the head.
const LINED: [f32; 2] = [0.942, 2.645];
/// Half the thickness of what stops a player beside glass. Glass is thicker,
/// so a ray still meets that first.
const GUARD: f32 = 0.005;
/// Where the plate under the rail of today's stairs ends at the foot and at the
/// head: from the head, and over the line through the noses.
const PLATE: [[f32; 2]; 2] = [[3.478, 0.946], [1.076, 1.034]];
/// The same over that line on the other side, where glass goes up to 1.63 m.
const BESIDE: f32 = 1.1;
/// The guards reach this high over the line, up to the second place. From there
/// on the floor above closes the side too, and past the last one alone.
const REACH: f32 = 0.904;
const CLOSED: [f32; 2] = [1.24, 0.975];
/// Over the three steps at the foot, where the glass is no higher.
const FIRST: f32 = 0.92;
/// Two boxes side by side share this much.
const SHARED: f32 = 0.02;

/// Low and high end of each axis: across, along the flight, up.
type Faces = [[Option<Look>; 2]; 3];
const WOOD: Option<Look> = Some(Look::Walnut);
const PALE: Option<Look> = Some(Look::Pale);
const NONE: Faces = [[None; 2]; 3];
/// The axis which the boards or the marble follow.
const ACROSS: usize = 0;
const LONG: usize = 1;
const UP: usize = 2;

/// A box as one lays it out: its two corners, and whether it lies along the
/// slope. Then the second axis runs down it.
#[derive(Clone, Copy)]
struct Block {
    ends: [[f32; 3]; 2],
    tilted: bool,
    faces: Faces,
    grain: usize,
    stops: bool,
    /// It belongs to the floor above.
    above: bool,
}

/// An upright box from ranges of `u`, `v` and `z`, only to look at.
fn upright([u, v, z]: [[f32; 2]; 3], faces: Faces, grain: usize) -> Block {
    Block {
        ends: [0, 1].map(|i| [u[i], v[i], z[i]]),
        tilted: false,
        faces,
        grain,
        stops: false,
        above: false,
    }
}

/// A tilted one from ranges of `u`, `along` and `off`.
fn tilted([u, along, off]: [[f32; 2]; 3], faces: Faces) -> Block {
    Block {
        tilted: true,
        ..upright([u, [-along[1], -along[0]], off], faces, LONG)
    }
}

fn stops(b: Block) -> Block {
    Block { stops: true, ..b }
}

fn above(b: Block) -> Block {
    Block { above: true, ..b }
}

/// The same range on the other side as well.
fn both(u: [f32; 2]) -> [[f32; 2]; 2] {
    [u, [-u[1], -u[0]]]
}

/// The hole in the floor over a flight, and in the ceiling under that floor.
pub(super) fn hole(shaft: Shaft) -> Rect {
    shaft.rect(HOLE[0], HOLE[1])
}

/// A flight from the floor of `level`, for the model of that floor. What lies
/// around its opening belongs to the floor above. The face of each floor is
/// `well::FACE` over its deck. `under` is the face of the ceiling, over the
/// deck it hangs from.
///
/// Of two faces in one plane the first one wins, so the light edge of a step
/// comes before its walnut.
///
/// All that stops a player is square to the house: the file of a model has no
/// place for a tilted box. `rail` is the side of the rail of today's stairs, as
/// for `ship::flight`. The flight looks the same on both sides, but the camera
/// has less room there.
pub(super) fn parts(shaft: Shaft, level: usize, under: f32, rail: f32) -> Vec<Solid> {
    let blocks = blocks(under, rail).into_iter();
    blocks.map(|b| placed(b, shaft, level)).collect()
}

fn blocks(under: f32, rail: f32) -> Vec<Block> {
    let floor = WALL_HEIGHT + well::FACE;
    let mut out = steps(floor);
    out.extend(body(floor));
    out.extend(lining(floor, WALL_HEIGHT + under));
    out.extend(rails(floor));
    out.extend(
        [-1., 1.]
            .into_iter()
            .flat_map(|side| beside(side, side == rail)),
    );
    out.extend(guards());
    out
}

/// The steps, and the edge of the floor above as the last one.
fn steps(floor: f32) -> Vec<Block> {
    let all: Vec<_> = ship::steps().collect();
    let u = [-HALF, HALF];
    let edge = |u, nose: f32, top: f32| {
        let at = [u, [nose - EDGE[0], nose], [top - EDGE[1], top]];
        upright(at, [[None; 2], [None, PALE], [PALE; 2]], ACROSS)
    };
    let mut out = Vec::new();
    let mut below = 0.;
    for (i, &[nose, top]) in all.iter().enumerate() {
        // Under the riser of the next step, or into the floor above.
        let back = all.get(i + 1).map_or(HOLE[1][0] - INTO, |n| n[0] - 0.02);
        let z = [below - LAP, top];
        out.push(edge(u, nose, top));
        let faces = [[None; 2], [None, WOOD], [None, WOOD]];
        out.push(upright([u, [back, nose - LEDGE], z], faces, ACROSS));
        // One box stops a foot for both, at the edge. It goes on inside the
        // strings to their outside and stops a player for them as well.
        let wide = [-STRING[1], STRING[1]];
        out.push(stops(upright([wide, [back, nose], z], NONE, ACROSS)));
        below = top;
    }
    let riser = [u, [-0.02, -LEDGE], [below - LAP, floor - 0.02]];
    out.push(upright(riser, [[None; 2], [None, WOOD], [None; 2]], ACROSS));
    // From one side of the opening to the other.
    let last = edge([-LINED[0], LINED[0]], 0., floor);
    out.push(above(stops(last)));
    out
}

/// Both strings and the underside, from inside the lower floor into the upper
/// one. The steps in them stop a player.
fn body(floor: f32) -> Vec<Block> {
    let along = [
        ship::along_up(well::FACE - 0.01, UPPER),
        ship::along_up(floor - 0.004, UPPER),
    ];
    let faces = [[WOOD; 2], [None; 2], [WOOD; 2]];
    let string = |u| tilted([u, along, [LOWER, UPPER]], faces);
    let mut out: Vec<_> = both(STRING).map(string).into();
    let faces = [[None; 2], [None; 2], [WOOD, None]];
    out.push(tilted([[-HALF, HALF], along, BELOW], faces));
    out
}

/// Pale stone around the opening. At the head it stays under the floor.
fn lining(floor: f32, ceiling: f32) -> Vec<Block> {
    let [side, far] = LINED;
    let [_, [head, end]] = HOLE;
    let z = [ceiling - OUT, floor + OUT];
    let v = [head - INTO, end + INTO];
    let all = [[PALE; 2]; 3];
    let mut out: Vec<_> = both([side, HOLE[0][1] + INTO])
        .map(|u| upright([u, v, z], all, LONG))
        .into();
    let across = [-side, side];
    out.push(upright([across, [far, end + INTO], z], all, ACROSS));
    let z = [ceiling - OUT, floor - 0.02];
    let faces = [[None; 2], [PALE; 2], [PALE, None]];
    out.push(upright([across, [head - INTO, -0.02], z], faces, ACROSS));
    out.into_iter().map(above).collect()
}

/// Walnut on the glass: down the slope to a post, and around the opening on
/// two posts at the head, where both meet. The glass stops a player before it.
fn rails(floor: f32) -> Vec<Block> {
    let around = |at: f32| [at - SLIM, at + SLIM];
    let all = [[WOOD; 2]; 3];
    let head = [-2. * SLIM, 0.];
    let top = WALL_HEIGHT + ship::GUARD;
    let cap = [top - 0.02, top + 0.02];
    // Where its upper corners lie at the foot and at the head.
    let along = [POST + 0.035, 0.].map(|v| ship::along_to(v, RAIL[1]));
    let mut out = Vec::new();
    for side in [-1., 1.] {
        let (glass, pane) = (around(side * GLASS), around(side * ship::PANE));
        out.push(tilted([glass, along, RAIL], all));
        // A little slimmer than the rail it goes into.
        let slim = [glass[0] + 0.003, glass[1] - 0.003];
        out.push(upright([slim, around(POST), [0.01, 0.949]], all, UP));
        // Level from the rail to the post.
        let mut u = [GLASS - SLIM - 0.003, ship::PANE - SLIM].map(|u| u * side);
        u.sort_by(f32::total_cmp);
        let z = [floor + 0.877, floor + 0.922];
        out.push(above(upright([u, head, z], all, ACROSS)));
        let z = [floor - 0.01, cap[0]];
        out.push(above(upright([pane, head, z], all, UP)));
        let v = [head[0], ship::far() - SLIM];
        out.push(above(upright([pane, v, cap], all, LONG)));
    }
    // The pane there reaches 6.7 cm further on each side.
    let across = ship::PANE + 0.07;
    let far = [[-across, across], around(ship::far()), cap];
    out.push(above(upright(far, all, ACROSS)));
    out
}

/// What stops a player on one side of the steps, even if somebody breaks the
/// glass: upright boxes in the plane of the glass, one after the other up the
/// flight. The camera stops at them as well. So none of them is outside of this
/// glass and of what stands there today, which makes them short on the side of
/// the rail.
fn beside(side: f32, rail: bool) -> Vec<Block> {
    let u = [side * GLASS - GUARD, side * GLASS + GUARD];
    let slice = |v: [f32; 2], z: [f32; 2]| stops(upright([u, v, z], NONE, UP));
    let steps: Vec<_> = ship::steps().collect();
    let (stone, model) = steps.split_at(ship::STEPS.len());
    // The glass ends in a slanted edge there, and nothing is below it.
    let first = |&[nose, top]: &[f32; 2]| {
        let low = pane_foot(nose).max(top - SHARED);
        let next = nose - (stone[0][0] - stone[1][0]);
        slice([next - SHARED, nose], [low, top + FIRST])
    };
    let mut out: Vec<_> = stone.iter().map(first).collect();
    let [[a, low], [b, high]] = PLATE;
    let over = |v: f32| {
        if rail {
            low + (high - low) * (a - v) / (a - b) - 0.002
        } else {
            BESIDE
        }
    };
    let mut from = model[0][0];
    while from > CLOSED[1] {
        let top = ship::height(from) + over(from);
        let [mut to, _] = ship::on_slope(ship::along_up(top - REACH, 0.), 0.);
        if to < CLOSED[0] {
            to = CLOSED[1];
        }
        // Into the step under its lower end.
        let step = model.iter().rfind(|s| s[0] > from - 0.001).unwrap();
        out.push(slice([to - SHARED, from], [step[1] - SHARED, top]));
        from = to;
    }
    out
}

/// What stops a player at the opening in the floor above.
fn guards() -> Vec<Block> {
    let around = |at: f32| [at - GUARD, at + GUARD];
    let (z, far) = ([WALL_HEIGHT, WALL_HEIGHT + ship::GUARD], ship::far());
    let mut out = Vec::new();
    for side in [-1., 1.] {
        let over = [around(side * ship::PANE), [-0.03, far], z];
        out.push(above(stops(upright(over, NONE, UP))));
    }
    let across = [-ship::PANE, ship::PANE];
    out.push(above(stops(upright([across, around(far), z], NONE, UP))));
    out
}

/// Lower edge of the glass, inside the string, and its scale. Its upper edge
/// ends in the rail.
const FOOT: f32 = -0.29;
const PANES: usize = 2;
const PANE: [[f32; 3]; 2] = ship::LONG_BOX;
const SCALE: f32 = (RAIL[0] + 0.02 - FOOT) / (PANE[1][2] - PANE[0][2]);
/// Between two panes.
const JOINT: f32 = 0.004;

/// Both ends of the glass beside a flight, along the slope. The upper corner
/// at the foot lies in the post there.
fn glass_ends() -> [f32; 2] {
    let from = ship::along_to(POST, RAIL[0] + 0.02);
    let long = PANES as f32 * (PANE[1][0] - PANE[0][0]) * SCALE;
    [from, from + long + (PANES - 1) as f32 * JOINT]
}

/// Height of the slanted end of the glass at the foot, `v` from the head.
fn pane_foot(v: f32) -> f32 {
    let along = glass_ends()[0];
    let [low, high] = [FOOT, RAIL[0]].map(|off| ship::on_slope(along, off));
    low[1] + (v - low[0]) * (high[1] - low[1]) / (high[0] - low[0]) + 0.002
}

/// The glass of a flight in its own frame, as the pieces of `ship::flight`.
pub(super) fn glass() -> Vec<Extra> {
    let [from, to] = glass_ends();
    let step = (to - from + JOINT) / PANES as f32;
    let mut out = Vec::new();
    for side in [-1., 1.] {
        out.extend((0..PANES).map(|i| {
            let along = from + i as f32 * step;
            ship::raked(side * GLASS, along, FOOT, SCALE)
        }));
    }
    out.extend(ship::guards());
    out
}

/// A block from the frame of its flight to that of the house. An upright one
/// lies square to the house in every turn of the flight.
fn placed(b: Block, shaft: Shaft, level: usize) -> Solid {
    let [lo, hi] = b.ends;
    let mid: [f32; 3] = std::array::from_fn(|i| (lo[i] + hi[i]) * 0.5);
    let size: [f32; 3] = std::array::from_fn(|i| (hi[i] - lo[i]) * 0.5);
    let axis = |[u, v, z]: [f32; 3]| {
        let ([x, y], [a, b]) = (shaft.point(u, v), shaft.point(0., 0.));
        [x - a, y - b, z]
    };
    let ([v, z], axes) = if b.tilted {
        let (sin, cos) = ship::slope().sin_cos();
        let axes = [[1., 0., 0.], [0., cos, -sin], [0., sin, cos]];
        (ship::on_slope(-mid[1], mid[2]), axes.map(axis))
    } else {
        ([mid[1], mid[2]], SQUARE)
    };
    let [x, y] = shaft.point(mid[0], v);
    // Its own axes and ends for those of the layout.
    let of = |i: usize| match shaft.turn {
        _ if b.tilted || i == UP => (i, false),
        0 => (i, false),
        90 => (1 - i, i == 0),
        180 => (i, true),
        _ => (1 - i, i == 1),
    };
    let grain = (0..3).find(|&i| of(i).0 == b.grain).unwrap_or(UP);
    let skins = std::array::from_fn(|n| {
        let (i, end) = (n / 2, n % 2);
        let (from, back) = of(i);
        let look = b.faces[from][if back { 1 - end } else { end }]?;
        // The picture stands upright on a wall and follows Y on a floor.
        let turned = if i == UP { grain == 0 } else { grain != UP };
        Some(Skin {
            look,
            k: 1.,
            turned,
        })
    });
    Solid {
        middle: [x, y, z + level as f32 * WALL_HEIGHT],
        half: std::array::from_fn(|i| size[of(i).0]),
        axes,
        skins,
        stops: b.stops,
        drawn: b.faces != NONE,
        floor: level + usize::from(b.above),
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::mansionplan::shaft::Make;
    use super::super::super::onemodel::mesh;
    use super::super::ascent::Climb;
    use super::super::property::Dice;
    use super::super::sheet::Stone;
    use super::*;

    /// Face of the ceiling over the deck, as the houses have it.
    const UNDER: f32 = -0.35;
    const TURNS: [u16; 4] = [0, 90, 180, 270];

    fn shaft(turn: u16) -> Shaft {
        let make = Make::Ship;
        let lip = if turn == 0 { [0.; 2] } else { [1.2, -0.7] };
        Shaft { lip, turn, make }
    }

    /// A floor of a house around a hole. The sides of the hole are not drawn.
    fn deck(hole: Option<Rect>, floor: usize) -> Vec<Solid> {
        let z = floor as f32 * WALL_HEIGHT;
        let skin = |look| {
            let turned = false;
            Some(Skin {
                look,
                k: 1.,
                turned,
            })
        };
        let mut skins = [None; 6];
        (skins[4], skins[5]) = (skin(Look::Plaster), skin(Look::Grey));
        let part = |[a, b, c, d]: [f32; 4]| {
            let (lo, hi) = ([a, b, z + UNDER], [c, d, z + well::FACE]);
            Solid::between(floor, lo, hi, skins)
        };
        let Some(Rect { min, max }) = hole else {
            return vec![part([-9., -9., 9., 9.])];
        };
        let all = [
            [-9., -9., min[0], 9.],
            [max[0], -9., 9., 9.],
            [min[0], -9., max[0], min[1]],
            [min[0], max[1], max[0], 9.],
        ];
        all.map(part).into()
    }

    /// A flight between its two floors.
    fn between(shaft: Shaft, level: usize) -> Vec<Solid> {
        railed(shaft, level, 1.)
    }

    /// The same with the rail of today's stairs on the side `rail`.
    fn railed(shaft: Shaft, level: usize, rail: f32) -> Vec<Solid> {
        let mut all = parts(shaft, level, UNDER, rail);
        all.extend(deck(None, level));
        all.extend(deck(Some(hole(shaft)), level + 1));
        all
    }

    /// The glass from the frame of the flight to that of the house.
    fn standing(shaft: Shaft, level: usize) -> Vec<Extra> {
        let to = |p: Extra| {
            let [x, y] = shaft.point(p.at[0], p.at[1]);
            Extra {
                at: [x, y, p.at[2] + level as f32 * WALL_HEIGHT],
                heading: p.heading + f32::from(shaft.turn),
                ..p
            }
        };
        glass().into_iter().map(to).collect()
    }

    fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
        (0..3).map(|i| a[i] * b[i]).sum()
    }

    /// The ranges it takes along the axes of the house.
    fn reach(p: &Solid) -> [[f32; 2]; 3] {
        std::array::from_fn(|i| {
            let far = (0..3)
                .map(|k| (p.axes[k][i] * p.half[k]).abs())
                .sum::<f32>();
            [p.middle[i] - far, p.middle[i] + far]
        })
    }

    #[test]
    fn a_player_climbs_the_flight_of_the_model_as_the_pieces_of_today() {
        for turn in TURNS {
            for level in 0..2 {
                let shaft = shaft(turn);
                let all = between(shaft, level);
                // It holds without the glass too, which a player can break.
                for glass in [standing(shaft, level), Vec::new()] {
                    let found = Climb::new(&all, &glass).faults(shaft, level);
                    assert!(found.is_empty(), "{turn} {level}: {found:#?}");
                }
            }
        }
        let new = Climb::new(&between(shaft(0), 0), &[]);
        for rail in [-1., 1.] {
            let today = Climb::new(&[], &ship::flight(rail, Stone::Grey));
            for i in 1..400 {
                let v = i as f32 * 0.01 + 0.0033;
                for u in [-0.75, -0.3, 0.3, 0.75] {
                    let from = [u, v, ship::height(v) + 0.5];
                    let [new, old] = [&new, &today].map(|c| c.carries(from).unwrap());
                    assert!((new - old).abs() < 0.0025, "{u} {v}: {new} {old}");
                }
            }
        }
    }

    #[test]
    fn a_flight_of_the_model_stays_in_its_place() {
        // The place which every plan of a house keeps free for it.
        let place = shaft(0).end(true).barrier;
        for turn in TURNS {
            let all = parts(shaft(turn), 1, UNDER, 1.);
            // Without the slices beside the steps: 60 to look at, a box for
            // each of the 20 steps and three guards above. The edge of the
            // floor above is to look at and stops a foot too.
            let beside = beside(1., true).len() + beside(-1., false).len();
            assert_eq!(all.len(), 60 + 20 + 3 + beside);
            assert_eq!(all.iter().filter(|p| p.stops).count(), 1 + 20 + 3 + beside);
            assert!(all.iter().all(|p| !p.stops || p.axes == SQUARE));
            for p in &all {
                for i in 0..3 {
                    let [a, b, c] = [0, 1, 2].map(|k| p.axes[(i + k) % 3]);
                    let cross: [f32; 3] = std::array::from_fn(|k| {
                        let [m, n] = [(k + 1) % 3, (k + 2) % 3];
                        a[m] * b[n] - a[n] * b[m]
                    });
                    assert!((0..3).all(|k| (cross[k] - c[k]).abs() < 1e-5));
                    assert!(p.half[i] > 0.001, "{p:?}");
                }
                assert_eq!(p.drawn, p.skins.iter().any(|s| s.is_some()));
                assert!(p.drawn || p.stops);
                let [.., z] = reach(p);
                assert!(p.floor == 1 || p.floor == 2 && z[0] > 2. * WALL_HEIGHT + UNDER - 0.005);
            }
        }
        for (n, p) in parts(shaft(0), 0, UNDER, 1.).iter().enumerate() {
            let [u, v, z] = reach(p);
            assert!(u[0] >= place.min[0] && u[1] <= place.max[0], "{n} {u:?}");
            assert!(v[1] <= place.max[1] && z[1] < 5.13, "{n} {v:?} {z:?}");
            // What lies past the head is inside the floor above.
            let inside = z[0] > WALL_HEIGHT + UNDER && z[1] < WALL_HEIGHT + well::FACE + 0.005;
            let tilted = p.axes != SQUARE;
            assert!(v[0] >= place.min[1] - 1e-5 || tilted || inside, "{n} {v:?}");
            // Nothing comes out of the ceiling under the lower floor.
            assert!(z[0] > UNDER + 0.02, "{n} {z:?}");
        }
    }

    /// The boards of a step run across it in every turn of the flight, and the
    /// light edge looks to the foot.
    #[test]
    fn a_step_looks_the_same_in_every_turn() {
        for turn in TURNS {
            let shaft = shaft(turn);
            let all = parts(shaft, 0, UNDER, 1.);
            let [[ax, ay], [bx, by]] = [shaft.point(0., 0.), shaft.point(0., 1.)];
            let foot = [bx - ax, by - ay];
            let front = if foot[0].abs() > 0.5 { 0 } else { 2 };
            let front = front + usize::from(foot[front / 2] > 0.);
            for (p, look) in [(&all[0], Look::Pale), (&all[1], Look::Walnut)] {
                let [front, top] = [p.skins[front], p.skins[5]].map(Option::unwrap);
                assert_eq!([front.look, top.look], [look; 2], "{turn}");
                assert!(front.turned);
                assert_eq!(top.turned, turn % 180 == 0, "{turn}");
                let wide = if turn % 180 == 0 { 0 } else { 1 };
                assert!((p.half[wide] - HALF).abs() < 1e-5);
            }
        }
    }

    /// Where a look enters a drawn part, and what is on that side.
    fn enters(p: &Solid, from: [f32; 3], way: [f32; 3]) -> Option<(f32, Option<Look>)> {
        let off = std::array::from_fn(|i| from[i] - p.middle[i]);
        let (mut near, mut far, mut face) = (0f32, 1f32, None);
        for i in 0..3 {
            let (at, step) = (dot(off, p.axes[i]), dot(way, p.axes[i]));
            if step.abs() < 1e-7 {
                if at.abs() > p.half[i] {
                    return None;
                }
                continue;
            }
            let [s, t] = [-p.half[i], p.half[i]].map(|h| (h - at) / step);
            if s.min(t) > near {
                near = s.min(t);
                face = p.skins[2 * i + usize::from(step < 0.)].map(|s| s.look);
            }
            far = far.min(s.max(t));
        }
        (near > 0. && near < far).then_some((near, face))
    }

    /// The first side a look meets: how far, of which part and what is on it.
    /// Of sides in one place the first drawn one wins.
    fn meant(all: &[Solid], from: [f32; 3], way: [f32; 3]) -> Option<(f32, usize, Option<Look>)> {
        let long = dot(way, way).sqrt();
        let hits: Vec<_> = all.iter().map(|p| enters(p, from, way)).collect();
        let near = hits.iter().flatten().map(|h| h.0).reduce(f32::min)?;
        let first = |h: &Option<(f32, Option<Look>)>| h.is_some_and(|h| (h.0 - near) * long < 5e-4);
        let drawn = |h: &Option<(f32, Option<Look>)>| first(h) && h.is_some_and(|h| h.1.is_some());
        let i = hits
            .iter()
            .position(drawn)
            .or(hits.iter().position(first))?;
        Some((near, i, hits[i]?.1))
    }

    /// A look at the flight from anywhere around it, on both floors.
    fn look(dice: &mut Dice, n: usize, all: &[Solid]) -> Option<([f32; 3], [f32; 3])> {
        let mut roll = |lo: f32, hi: f32| lo + (hi - lo) * dice.roll(100_001) as f32 / 100_000.;
        let floor = if n % 2 == 0 { 0. } else { WALL_HEIGHT };
        let from = [roll(-3., 3.), roll(-3., 7.), floor + roll(0.05, 2.1)];
        let to = [roll(-1.1, 1.1), roll(-0.2, 4.3), roll(0., 5.2)];
        let on = |p: &Solid| {
            let off = std::array::from_fn(|i| from[i] - p.middle[i]);
            (0..3).all(|i| dot(off, p.axes[i]).abs() <= p.half[i] + 0.01)
        };
        // Nobody looks from the hollow between the steps and the underside.
        let [nose, top] = ship::on_slope(0., 0.);
        let (sin, cos) = ship::slope().sin_cos();
        let off = (from[2] - top) * cos + (from[1] - nose) * sin;
        let hollow = from[0].abs() < HALF && (BELOW[0]..0.).contains(&off);
        let free = !hollow && !all.iter().any(on);
        free.then(|| (from, std::array::from_fn(|i| (to[i] - from[i]) * 3.)))
    }

    #[test]
    fn no_look_goes_into_a_side_which_is_not_drawn() {
        let mut all = between(shaft(0), 0);
        all.retain(|p| p.drawn);
        let mut dice = Dice(77);
        let (mut met, mut seen) = (0, vec![0; all.len()]);
        for n in 0..120_000 {
            let Some((from, way)) = look(&mut dice, n, &all) else {
                continue;
            };
            let Some((near, i, face)) = meant(&all, from, way) else {
                continue;
            };
            let at: [f32; 3] = std::array::from_fn(|i| from[i] + way[i] * near);
            // The floors of this test end 9 m away.
            if at.iter().any(|v| v.abs() > 8.) {
                continue;
            }
            assert!(face.is_some(), "{from:?} looks into {i} at {at:?}");
            seen[i] += 1;
            met += 1;
        }
        assert!(met > 50_000, "{met}");
        // And no part of the flight is drawn for nothing.
        let never: Vec<_> = (0..all.len() - 5).filter(|&i| seen[i] == 0).collect();
        assert!(never.is_empty(), "{never:?}");
    }

    /// Of two such faces the first one wins, and that has to be the light edge.
    #[test]
    fn only_the_light_edge_lies_in_the_face_of_another_part() {
        let mut all = between(shaft(0), 0);
        all.retain(|p| p.drawn);
        let mut edges = 0;
        for (i, a) in all.iter().enumerate() {
            for (j, b) in all.iter().enumerate().skip(i + 1) {
                if (0..3).any(|k| dot(a.axes[k], b.axes[k]) < 0.9999) {
                    continue;
                }
                let off = std::array::from_fn(|i| b.middle[i] - a.middle[i]);
                let off = a.axes.map(|x| dot(off, x));
                let over = |k: usize| a.half[k] + b.half[k] - off[k].abs();
                for n in 0..6 {
                    let (k, out) = (n / 2, (n % 2) as f32 * 2. - 1.);
                    let plane = off[k] + out * (b.half[k] - a.half[k]);
                    let wide = (0..3).filter(|&o| o != k).all(|o| over(o) > 0.0005);
                    let (Some(x), Some(y)) = (a.skins[n], b.skins[n]) else {
                        continue;
                    };
                    if !wide || plane.abs() > 0.0015 {
                        continue;
                    }
                    let edge = n == 5 && [x.look, y.look] == [Look::Pale, Look::Walnut];
                    assert!(edge, "side {n} of {i} and {j}: {a:?} {b:?}");
                    edges += 1;
                }
            }
        }
        assert_eq!(edges, ship::steps().count());
    }

    #[test]
    fn the_glass_beside_the_steps_ends_in_the_rail_and_in_the_string() {
        let glass = glass();
        assert_eq!(glass.len(), 2 * PANES + 3);
        // A corner of a pane as `u`, `along` and `off`.
        let (sin, cos) = ship::slope().sin_cos();
        let [nose, top] = ship::on_slope(0., 0.);
        let seen = |p: &Extra, c: [f32; 3]| {
            let by = super::super::site::turned(c.map(|v| v * p.scale), p);
            let [u, v, z] = [
                p.at[0] + by[0],
                p.at[1] + by[1] - nose,
                p.at[2] + by[2] - top,
            ];
            [u, z * sin - v * cos, z * cos + v * sin]
        };
        let [lo, hi] = PANE;
        for beside in glass[..2 * PANES].chunks(PANES) {
            let ends = beside.iter().map(|p| {
                let foot = seen(p, [hi[0], 0., lo[2]]);
                let head = seen(p, [lo[0], 0., hi[2]]);
                for u in [foot[0], head[0]] {
                    assert!((u.abs() - GLASS).abs() < 0.001, "{u}");
                }
                assert!(foot[2] > LOWER + 0.02 && foot[2] < UPPER - 0.2, "{foot:?}");
                assert!(
                    head[2] > RAIL[0] + 0.01 && head[2] < RAIL[1] - 0.01,
                    "{head:?}"
                );
                [foot[1], head[1]]
            });
            let ends: Vec<_> = ends.collect();
            for w in ends.windows(2) {
                assert!((0.002..0.006).contains(&(w[1][0] - w[0][1])), "{ends:?}");
            }
            // From the post at the foot up through the opening.
            let [v, _] = ship::on_slope(ends[0][0], RAIL[0] + 0.02);
            assert!((v - POST).abs() < 0.01, "{v}");
            let [v, z] = ship::on_slope(ends[PANES - 1][1], RAIL[0] + 0.02);
            assert!(z > WALL_HEIGHT + well::FACE && v > HOLE[1][0], "{v} {z}");
        }
    }

    /// The finished boxes, back in the metres of the house.
    fn obstacles(house: &mesh::House) -> Vec<Solid> {
        let storeys = house.storeys.iter();
        let all = storeys.flat_map(|s| s.obstacles.iter().map(move |o| (s, o)));
        let solid = |(s, o): (&mesh::Storey, &mesh::Obstacle)| Solid {
            middle: std::array::from_fn(|i| s.origin[i] + o.middle[i]),
            half: o.half,
            axes: o.axes,
            skins: [None; 6],
            stops: true,
            drawn: false,
            floor: s.floor,
        };
        all.map(solid).collect()
    }

    #[test]
    fn a_player_climbs_the_finished_boxes_as_the_pieces_of_today() {
        for turn in TURNS {
            for (level, sheets) in [(0, false), (1, true)] {
                let shaft = shaft(turn);
                let house = mesh::build(&between(shaft, level), sheets).unwrap();
                let boxes = obstacles(&house);
                let new = Climb::new(&boxes, &[]);
                let found = new.faults(shaft, level);
                assert!(found.is_empty(), "{turn} {level}: {found:#?}");
                let base = level as f32 * WALL_HEIGHT;
                let today = Climb::new(&[], &ship::flight(1., Stone::Grey));
                let noses: Vec<_> = ship::steps().map(|s| s[0]).collect();
                for i in 1..400 {
                    let v = i as f32 * 0.01 + 0.0033;
                    // A box ends up to 2 mm behind the front of its part.
                    if noses.iter().any(|n| (n - v).abs() < 0.0035) {
                        continue;
                    }
                    for u in [-0.75, -0.3, 0.3, 0.75] {
                        let z = ship::height(v) + 0.5;
                        let [x, y] = shaft.point(u, v);
                        let new = new.carries([x, y, base + z]).unwrap() - base;
                        let old = today.carries([u, v, z]).unwrap();
                        assert!((new - old).abs() < 0.0025, "{u} {v}: {new} {old}");
                    }
                }
                // One for each step and slice, and the floor under them.
                let own = boxes.iter().filter(|b| b.floor == level).count();
                assert!(own <= 65, "{turn}: {own} boxes");
                assert!(boxes.iter().all(|b| b.axes == SQUARE));
            }
        }
    }

    /// The finished boxes of a flight, `from` its head: across, along, up.
    fn seen(boxes: &[Solid], shaft: Shaft) -> Vec<[[f32; 2]; 3]> {
        let of = |b: &Solid| {
            let [x, y, z] = reach(b);
            let [a, c] = [0, 1].map(|i| shaft.seen([x[i], y[i]]));
            let sorted = |i: usize| [a[i].min(c[i]), a[i].max(c[i])];
            [sorted(0), sorted(1), z]
        };
        boxes.iter().map(of).collect()
    }

    /// Without any glass: whoever stands on a step and goes to the side is
    /// stopped at every height from 0.6 to 0.9 m over it.
    #[test]
    fn nobody_gets_past_the_guards_when_the_glass_is_gone() {
        for turn in TURNS {
            for (level, rail) in [(0, 1.), (1, -1.)] {
                let shaft = shaft(turn);
                let house = mesh::build(&railed(shaft, level, rail), false).unwrap();
                let boxes = seen(&obstacles(&house), shaft);
                let base = level as f32 * WALL_HEIGHT;
                let steps: Vec<_> = ship::steps().collect();
                for side in [-1., 1.] {
                    for i in 1..400 {
                        let v = i as f32 * 0.01 + 0.0033;
                        // A finished step begins 2 mm behind its front.
                        let [_, tread] = *steps.iter().rfind(|s| s[0] - 0.002 > v).unwrap();
                        // From inside of the strings to the wall of the opening.
                        let stopped = |up: f32| {
                            let z = base + tread + up;
                            boxes.iter().any(|[u, along, high]| {
                                let u = [u[0] * side, u[1] * side];
                                u[0].max(u[1]) > 0.8
                                    && u[0].min(u[1]) < 1.1
                                    && (along[0]..along[1]).contains(&v)
                                    && (high[0]..high[1]).contains(&z)
                            })
                        };
                        let what = format!("{turn} {level} {side} {v:.2}");
                        for k in 0..=30 {
                            let up = 0.6 + k as f32 * 0.01;
                            assert!(stopped(up), "{what} is open {up:.2} over its step");
                        }
                    }
                }
            }
        }
    }

    /// Whatever meets a slice beside the steps, as the camera does, meets the
    /// glass or something of today's stairs in the same place. So a slice stops
    /// it nowhere else.
    #[test]
    fn the_camera_meets_no_guard_where_nothing_stands_today() {
        let within = |x: f32, [lo, hi]: [f32; 2]| x > lo - 0.0002 && x < hi + 0.0002;
        // A pane from its lower corner at the foot, as in `ship::raked`.
        let pane = |v: f32, z: f32, along: [f32; 2], off: f32, scale: f32| {
            let (sin, cos) = ship::slope().sin_cos();
            let [nose, top] = ship::on_slope(0., 0.);
            let (back, up) = (nose - v, z - top);
            let high = (PANE[1][2] - PANE[0][2]) * scale;
            within(back * cos + up * sin, along) && within(up * cos - back * sin, [off, off + high])
        };
        let long = (PANE[1][0] - PANE[0][0]) * 1.8;
        let [[ya, foot], [yb, head]] = ship::RAIL.map(|[_, y, z]| [y, z]);
        for rail in [-1., 1.] {
            // What stands in the plane of the glass, as `ship` has it today.
            let today = |side: f32, v: f32, z: f32| {
                if side != rail {
                    return pane(v, z, [0.11, 0.11 + long], -0.35, 1.8);
                }
                // A plate from the steps up to 2 cm over the middle of the
                // rail at the foot and 5 cm under it at the head.
                let part = (ship::from_head(ya) - v) / (yb - ya);
                let top = WALL_HEIGHT + ship::over_floor(foot) + (head - foot) * part + 0.02
                    - 0.07 * part;
                (0. ..=1.).contains(&part) && z < top && z > ship::height(v)
            };
            let shaft = shaft(0);
            let house = mesh::build(&railed(shaft, 0, rail), false).unwrap();
            let mut seen = [0; 2];
            for [u, v, z] in seen_beside(&house, shaft) {
                let side = u[0].signum();
                seen[usize::from(side == rail)] += 1;
                // Nearer to the middle than either face of the glass.
                let thick = PANE[1][1].min(-PANE[0][1]) * SCALE;
                assert!(u.iter().all(|u| (u * side - GLASS).abs() < thick), "{u:?}");
                let at = |r: [f32; 2], i: i32| r[0] + (r[1] - r[0]) * i as f32 / 60.;
                for (i, k) in (0..=60).flat_map(|i| (0..=60).map(move |k| (i, k))) {
                    let (v, z) = (at(v, i), at(z, k));
                    // Drawn around it, and solid today as well.
                    let string = z < ship::height(v) + 0.02 && pane(v, z, [-9., 9.], LOWER, 1.);
                    let glass = pane(v, z, glass_ends(), FOOT, SCALE);
                    let free = !(string || glass || today(side, v, z));
                    assert!(!free, "{rail}: a slice at {side} {v:.3} {z:.3}");
                }
            }
            assert!(seen.iter().all(|n| *n > 10), "{seen:?}");
        }
    }

    /// The finished boxes in the plane of the glass beside the steps.
    fn seen_beside(house: &mesh::House, shaft: Shaft) -> Vec<[[f32; 2]; 3]> {
        let mut all = seen(&obstacles(house), shaft);
        all.retain(|[u, ..]| u[1] - u[0] < 0.02 && u[0].abs() < 0.9);
        all
    }

    /// Where a look first meets a triangle from its front, and its look.
    fn met(house: &mesh::House, from: [f32; 3], way: [f32; 3]) -> Option<(f32, Look)> {
        let cross = |a: [f32; 3], b: [f32; 3]| -> [f32; 3] {
            std::array::from_fn(|k| {
                let [m, n] = [(k + 1) % 3, (k + 2) % 3];
                a[m] * b[n] - a[n] * b[m]
            })
        };
        let less = |a: [f32; 3], b: [f32; 3]| -> [f32; 3] { std::array::from_fn(|i| a[i] - b[i]) };
        let mut best: Option<(f32, Look)> = None;
        for s in &house.storeys {
            let from = less(from, s.origin);
            for (look, m) in &s.meshes {
                for t in m.indices.chunks(3) {
                    let [a, b, c] = [0, 1, 2].map(|i| &m.vertices[usize::from(t[i])]);
                    if dot(a.normal, way) >= 0. {
                        continue;
                    }
                    let (e, f) = (less(b.at, a.at), less(c.at, a.at));
                    let p = cross(way, f);
                    let det = dot(e, p);
                    if det.abs() < 1e-12 {
                        continue;
                    }
                    let o = less(from, a.at);
                    let q = cross(o, e);
                    let [u, v, t] = [dot(o, p), dot(way, q), dot(f, q)].map(|x| x / det);
                    let inside = u >= -1e-4 && v >= -1e-4 && u + v <= 1.0002;
                    if inside && t > 0. && best.is_none_or(|b| t < b.0) {
                        best = Some((t, *look));
                    }
                }
            }
        }
        best
    }

    /// Every face of a flight that one can see is in the finished mesh, in its
    /// place and with its look.
    #[test]
    fn the_finished_mesh_shows_every_face_of_the_steps() {
        for turn in TURNS {
            let shaft = shaft(turn);
            let mut all = between(shaft, 0);
            let house = mesh::build(&all, turn % 180 == 0).unwrap();
            all.retain(|p| p.drawn);
            let to = |[u, v, z]: [f32; 3]| {
                let [x, y] = shaft.point(u, v);
                [x, y, z]
            };
            let see = |from: [f32; 3], at: [f32; 3], look: Look, what: &str| {
                let (from, at) = (to(from), to(at));
                let way = std::array::from_fn(|i| (at[i] - from[i]) * 2.);
                let hit = met(&house, from, way);
                let good = hit.is_some_and(|(t, l)| {
                    l == look && (t - 0.5).abs() * dot(way, way).sqrt() < 0.0025
                });
                assert!(good, "{turn}: {what} at {at:?} shows {hit:?}");
            };
            let mut next = ship::steps().map(|s| s[0]).skip(1);
            for [nose, top] in ship::steps() {
                let back = next.next().unwrap_or(0.);
                for i in 0..=30 {
                    let u = (i as f32 / 15. - 1.) * 0.765;
                    let down = |v: f32| ([u, v, top + 0.15], [u, v, top]);
                    let (from, at) = down(nose - 0.005);
                    see(from, at, Look::Pale, "the edge from above");
                    let (from, at) = down(nose - 0.03);
                    see(from, at, Look::Pale, "the edge from above");
                    for v in [nose - 0.04, (nose + back) * 0.5, back - LEDGE + 0.005] {
                        let (from, at) = down(v);
                        see(from, at, Look::Walnut, "a tread");
                    }
                    let front = |v: f32, z: f32| ([u, v + 0.15, z], [u, v, z]);
                    let (from, at) = front(nose, top - 0.015);
                    see(from, at, Look::Pale, "the front of an edge");
                    // The first one goes 1.8 cm into the floor.
                    for z in [top - 0.035, top - 0.1, top - 0.17] {
                        let (from, at) = front(nose - LEDGE, z);
                        see(from, at, Look::Walnut, "a riser");
                    }
                }
            }
        }
        // And all the rest of it from anywhere.
        let mut all = between(shaft(0), 0);
        let house = mesh::build(&all, false).unwrap();
        all.retain(|p| p.drawn);
        let mut dice = Dice(4_711);
        let mut same = 0;
        for n in 0..40_000 {
            let Some((from, way)) = look(&mut dice, n, &all) else {
                continue;
            };
            // Only well inside of a face: not where two of them meet.
            let Some((t, i, face)) = meant(&all, from, way) else {
                continue;
            };
            let clear = [[0.004, 0., 0.], [0., 0.004, 0.], [0., 0., 0.004]]
                .iter()
                .all(|by| {
                    [-1., 1.].iter().all(|s| {
                        let from = std::array::from_fn(|k| from[k] + by[k] * s);
                        meant(&all, from, way).is_some_and(|h| (h.1, h.2) == (i, face))
                    })
                });
            if !clear {
                continue;
            }
            let Some(face) = face else {
                continue;
            };
            let hit = met(&house, from, way);
            let long = dot(way, way).sqrt();
            let good = hit.is_some_and(|h| h.1 == face && (h.0 - t).abs() * long < 0.02);
            assert!(
                good,
                "{from:?} {way:?}: part {i} shows {face:?} at {t}, the mesh {hit:?}"
            );
            same += 1;
        }
        assert!(same > 10_000, "{same}");
    }
}
