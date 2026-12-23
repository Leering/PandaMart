//! A made-up house for tests, also for one in the game. No house of the title
//! and no drawing of a player.

use super::{Look, Skin, Solid};

pub(super) const PALE: Skin = skin(Look::Pale, 2.);
pub(super) const GREY: Skin = skin(Look::Grey, 1.5);
pub(super) const WALNUT: Skin = skin(Look::Walnut, 1.);
pub(super) const PLASTER: Skin = skin(Look::Plaster, 3.);
pub(super) const TIMBER: Skin = skin(Look::Timber, 1.);

pub(super) const fn skin(look: Look, k: f32) -> Skin {
    Skin {
        look,
        k,
        turned: false,
    }
}

/// A door or window: along the wall, then up.
pub(super) type Opening = [f32; 4];

/// A wall along X or Y between two corners, as closed stretches with a sill
/// and a lintel at each opening. Openings in order and apart. `faces` are its
/// broad sides, that towards 0 first.
pub(super) fn wall(
    floor: usize,
    along: usize,
    lo: [f32; 3],
    hi: [f32; 3],
    open: &[Opening],
    faces: [Skin; 2],
) -> Vec<Solid> {
    let mut skins = [Some(Skin::BESIDE); 6];
    skins[2 - 2 * along] = Some(faces[0]);
    skins[3 - 2 * along] = Some(faces[1]);
    let part = |from: f32, to: f32, low: f32, high: f32| {
        let (mut a, mut b) = (lo, hi);
        (a[along], b[along], a[2], b[2]) = (from, to, low, high);
        Solid::between(floor, a, b, skins)
    };
    let mut out = Vec::new();
    let mut from = lo[along];
    for &[a, b, low, high] in open {
        if a > from {
            out.push(part(from, a, lo[2], hi[2]));
        }
        if low > lo[2] {
            out.push(part(a, b, lo[2], low));
        }
        if high < hi[2] {
            out.push(part(a, b, high, hi[2]));
        }
        from = b;
    }
    if hi[along] > from {
        out.push(part(from, hi[along], lo[2], hi[2]));
    }
    out
}

/// Four parts around a hole, from `lo` to `hi`.
pub(super) fn ring(
    floor: usize,
    lo: [f32; 3],
    hi: [f32; 3],
    hole: [f32; 4],
    skins: [Option<Skin>; 6],
) -> [Solid; 4] {
    let part = |a: [f32; 2], b: [f32; 2]| {
        Solid::between(floor, [a[0], a[1], lo[2]], [b[0], b[1], hi[2]], skins)
    };
    let [x, y, u, v] = hole;
    [
        part([lo[0], lo[1]], [hi[0], y]),
        part([lo[0], v], [hi[0], hi[1]]),
        part([lo[0], y], [x, v]),
        part([u, y], [hi[0], v]),
    ]
}

/// Around X by an angle: its Y climbs.
pub(super) fn climbing(angle: f32) -> [[f32; 3]; 3] {
    let (s, c) = angle.sin_cos();
    [[1., 0., 0.], [0., c, s], [0., -s, c]]
}

pub(super) const FRONT0: [Opening; 3] = [
    [1.5, 3.5, 0.9, 2.4],
    [5., 6.2, 0., 2.2],
    [8., 10.5, 0.9, 2.4],
];
pub(super) const GARDEN0: [Opening; 2] = [[5., 8., 0., 2.4], [9., 11., 0.9, 2.4]];
pub(super) const WEST0: [Opening; 1] = [[3., 5., 0.9, 2.4]];
pub(super) const INSIDE0: [Opening; 1] = [[2., 3., 0., 2.1]];
pub(super) const FRONT1: [Opening; 2] = [[1., 4., 3.5, 6.1], [7., 11., 4.4, 5.9]];
pub(super) const GARDEN1: [Opening; 1] = [[2., 10., 4.4, 5.9]];
pub(super) const EAST1: [Opening; 1] = [[3., 5., 4.4, 5.9]];
pub(super) const INSIDE1: [Opening; 1] = [[6., 7., 3.5, 5.6]];
/// The hole over the stair: X, Y, X, Y.
pub(super) const WELL: [f32; 4] = [10.5, 2.75, 11.7, 6.75];

/// The house for tests, 12 x 8 m with two floors of 3.5 m, all in round
/// numbers. Its walls are pale stone outside and plaster inside.
pub fn sample() -> Vec<Solid> {
    made_up(false)
}

/// With `slope` the steps do not stop the player, but an unseen slope does.
pub(super) fn made_up(slope: bool) -> Vec<Solid> {
    let deck = [
        Some(GREY),
        Some(GREY),
        Some(GREY),
        Some(GREY),
        Some(PLASTER),
        Some(PALE),
    ];
    let mut base = deck;
    base[4] = None;
    let mut out = vec![Solid::between(0, [0., 0., -0.5], [12., 8., 0.], base)];
    for (floor, z, [front, garden, west, east]) in [
        (0, 0., [&FRONT0[..], &GARDEN0, &WEST0, &[]]),
        (1, 3.5, [&FRONT1, &GARDEN1, &[], &EAST1]),
    ] {
        let top = z + 3.2;
        // They cross in the corners of the house.
        let (low, high) = ([PALE, PLASTER], [PLASTER, PALE]);
        out.extend(wall(floor, 0, [0., 0., z], [12., 0.3, top], front, low));
        out.extend(wall(floor, 0, [0., 7.7, z], [12., 8., top], garden, high));
        out.extend(wall(floor, 1, [0., 0., z], [0.3, 8., top], west, low));
        out.extend(wall(floor, 1, [11.7, 0., z], [12., 8., top], east, high));
    }
    let (lo, hi) = ([4., 0.3, 0.], [4.2, 7.7, 3.2]);
    out.extend(wall(0, 1, lo, hi, &INSIDE0, [PALE, PLASTER]));
    let (lo, hi) = ([0.3, 4., 3.5], [9., 4.2, 6.7]);
    out.extend(wall(1, 0, lo, hi, &INSIDE1, [PALE, PLASTER]));
    out.extend(ring(1, [0., 0., 3.2], [12., 8., 3.5], WELL, deck));
    // Nineteen steps, the deck is the twentieth.
    for n in 0..19 {
        let y = 2. + 0.25 * n as f32;
        let top = 0.175 * (n + 1) as f32;
        let mut s = Solid::between(0, [10.5, y, 0.], [11.7, y + 0.25, top], [Some(WALNUT); 6]);
        s.stops = !slope;
        out.push(s);
    }
    let along = |middle: [f32; 3], half: [f32; 3]| Solid {
        middle,
        half,
        axes: climbing((0.7f32).atan()),
        skins: [Some(TIMBER); 6],
        stops: false,
        drawn: true,
        floor: 0,
    };
    // A hand rail which touches nothing.
    out.push(along([10.625, 4.5, 2.7], [0.025, 2.5, 0.025]));
    if slope {
        let mut s = along([11.1, 4.375, 1.68], [0.6, 2.9, 0.05]);
        (s.stops, s.drawn) = (true, false);
        out.push(s);
    }
    // The roof stands out by 0.4 and has an edge of 0.3.
    out.push(Solid::between(1, [-0.4, -0.4, 6.7], [12.4, 8.4, 7.], deck));
    out.extend(ring(
        1,
        [-0.4, -0.4, 7.],
        [12.4, 8.4, 7.3],
        [-0.2, -0.2, 12.2, 8.2],
        [Some(PALE); 6],
    ));
    out
}
