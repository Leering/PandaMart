//! What is built into the private rooms and those for guests, and panels and
//! ceilings. See shopmansionjoinery.rs, whose pieces these use.
use super::super::mansionplan::edit::Edge;
use super::super::onemodel::mesh::Look;
use super::builtin::{Fitter, Place, Range, Stuff, WALL};
use super::joinery::*;

/// Panels of a wall lie this far before it.
const PANEL: f32 = 0.03;

/// Panels as high as the room before a dark ground, which shows in the gaps.
fn panelling(f: &mut Fitter, p: &Place, wide: f32, panel: Stuff, frame: Stuff) {
    let high = f.high;
    f.put(p, p.u, [WALL, 0.01], [0., high], DARK);
    f.put(p, p.u, [WALL, PANEL], [0., 0.12], frame);
    f.put(p, p.u, [WALL, PANEL], [high - 0.10, high + 0.01], frame);
    for u in fields(p.u, count(p.long(), wide), 0.015) {
        f.put(p, u, [WALL, PANEL], [0.135, high - 0.115], panel);
    }
}

/// Panels on what is left of a wall. Furniture may stand before them.
fn panelled(f: &mut Fitter, edge: Edge, wide: f32, panel: Stuff, frame: Stuff) {
    for p in f.thin(edge, PANEL, [0., f.high]) {
        if p.long() > 0.3 {
            panelling(f, &p, wide, panel, frame);
        }
    }
}

/// The same on every wall but one.
pub(super) fn all_panelled(
    f: &mut Fitter,
    but: Option<Edge>,
    wide: f32,
    panel: Stuff,
    frame: Stuff,
) {
    for edge in EDGES.into_iter().filter(|e| Some(*e) != but) {
        panelled(f, edge, wide, panel, frame);
    }
}

/// Cloth on a wall, with one picture as wide as three panels.
const CLOTH: Stuff = Stuff::lying(Look::Cloth, 0.6);

/// Beams under the ceiling: along every wall, and across the room so that they
/// make fields. Where glass or panels reach the ceiling the first beam stays
/// away from the wall. A room gets them before what stands in it, because
/// bookcases and wardrobes end in them.
pub(super) fn coffers(f: &mut Fitter, stuff: Stuff, field: f32) {
    const DEEP: f32 = 0.13;
    const WIDE: f32 = 0.20;
    let z = [f.high - DEEP, f.high + 0.01];
    let [along, up] = [Edge::Front, Edge::Left].map(|e| f.whole(e));
    // From the line of the wall to the inner side of its beam.
    let beside = |e: Edge| {
        let p = f.whole(e);
        let u = [p.u[0] + 0.5, p.u[1] - 0.5];
        let all = [[0., 0.15], [0.05, 0.40], [0.50, 0.75]];
        let all = all.into_iter().skip(usize::from(!f.open(e)));
        all.into_iter().find(|&d| f.clear(&p, u, d, z))
    };
    let all = [Edge::Front, Edge::Rear, Edge::Left, Edge::Right].map(beside);
    let [Some(front), Some(rear), Some(left), Some(right)] = all else {
        return;
    };
    let [w, l] = [along.long(), up.long()];
    let x = |v: f32| along.u[0] + v;
    let [x0, x1] = [x(left[0]), x(w - right[0])];
    let mut all = vec![
        ([x0, x1], front),
        ([x0, x1], [l - rear[1], l - rear[0]]),
        ([x0, x(left[1])], [front[1], l - rear[1]]),
        ([x(w - right[1]), x1], [front[1], l - rear[1]]),
    ];
    if !all.iter().all(|&(u, d)| f.clear(&along, u, d, z)) {
        return;
    }
    let inside = [[left[1], w - right[1]], [front[1], l - rear[1]]];
    for (i, [a, b]) in inside.into_iter().enumerate() {
        let n = count(b - a, field);
        // Another number if a beam would meet a lamp.
        for n in [n, n + 1, n.saturating_sub(1), n + 2] {
            let mids = (1..n).map(|j| a + (b - a) * j as f32 / n as f32);
            let beams: Vec<_> = mids
                .map(|mid| {
                    let own = [mid - WIDE * 0.5, mid + WIDE * 0.5];
                    let cross = inside[1 - i];
                    if i == 0 {
                        (own.map(x), cross)
                    } else {
                        (cross.map(x), own)
                    }
                })
                .collect();
            if beams.iter().all(|&(u, d)| f.clear(&along, u, d, z)) {
                all.extend(beams);
                break;
            }
        }
    }
    for (u, d) in all {
        f.put(&along, u, d, z, stuff);
    }
}

/// A seat in the middle of a wall of cupboards, with stone behind it.
fn seat(f: &mut Fitter, p: &Place, own: &Palette, deep: f32) {
    let (high, u, over) = (f.high, p.u, 2.45);
    f.stop(p, u, [WALL, deep - 0.05], [0., 0.46]);
    f.put(p, u, [WALL, 0.02], [0.40, over], own.stone);
    f.put(p, u, [WALL, deep - 0.10], [0., 0.08], DARK);
    f.put(p, u, [WALL, deep - 0.05], [0.08, 0.40], own.wood);
    let soft = [u[0] + 0.03, u[1] - 0.03];
    f.put(p, soft, [0.02, deep - 0.03], [0.40, 0.48], CUSHION);
    f.put(p, u, [WALL, deep], [over, high + 0.01], own.front);
    f.put(p, u, [WALL, 0.28], [1.75, 1.79], own.board);
    for u in fields(u, 3, 0.2) {
        vase(f, p, (u[0] + u[1]) * 0.5, 0.26, 1.79, 0.45);
    }
}

/// Wardrobes with doors as high as the room, and a seat between them if the
/// wall is long enough.
fn wardrobes(f: &mut Fitter, p: &Place, own: &Palette) {
    let (high, deep) = (f.high, 0.60);
    let closed = |f: &mut Fitter, u: Range| {
        f.stop(p, u, [WALL, deep], [0., high]);
        f.put(p, u, [WALL, deep - 0.06], [0., 0.08], DARK);
        f.put(p, u, [WALL, deep - 0.02], [0.08, high + 0.01], own.front);
        for u in fields(u, count(u[1] - u[0], 0.6), 0.01) {
            f.put(p, u, [WALL, deep], [0.09, high - 0.05], own.front);
        }
    };
    if p.long() < 4.2 {
        closed(f, p.u);
        return;
    }
    let mid = (p.u[0] + p.u[1]) * 0.5;
    closed(f, [p.u[0], mid - 1.2]);
    closed(f, [mid + 1.2, p.u[1]]);
    seat(f, &p.cut([mid - 1.2, mid + 1.2]), own, deep);
}

/// Panels up to the ceiling behind the bed, shelves at both ends of that wall,
/// wardrobes on another one and cloth on the rest.
pub(super) fn bedroom(f: &mut Fitter) {
    let own = palette(f.style);
    coffers(f, WHITE_BOARD, 6.);
    if let Some(feature) = f.feature {
        for p in f.free(feature, 0.35, [0., f.high]) {
            if p.long() < 0.8 {
                continue;
            }
            let wide = p.long().min(1.4);
            // The shelves stand in the corner of the room, not at the bed.
            let [a, b] = p.wall.ends;
            let left = p.u[0] - a < b - p.u[1];
            let shelf = if left {
                [p.u[0], p.u[0] + wide]
            } else {
                [p.u[1] - wide, p.u[1]]
            };
            bookcase(f, &p.cut(shelf), &own);
        }
        panelled(f, feature, 0.9, own.wood, own.board);
    }
    let feature = f.feature;
    let worth = |e: Edge| f32::from(u8::from(Some(e) != feature));
    if let Some(p) = best(f, 0.60, 1.8, worth) {
        wardrobes(f, &p.at_most(7.2), &own);
    }
    all_panelled(f, feature, 1.1, CLOTH, own.board);
}

/// Doors of wood as high as the room with thin dark joints. In the middle of a
/// longer one there are shelves before pale stone, over drawers.
fn closets(f: &mut Fitter, p: &Place, own: &Palette) {
    let (high, deep) = (f.high, 0.58);
    f.stop(p, p.u, [WALL, deep], [0., high]);
    let [a, b] = p.u;
    if p.long() < 1.9 {
        tall_doors(f, p, own, deep);
        return;
    }
    let mid = (a + b) * 0.5;
    let half = (p.long() * 0.15).clamp(0.35, 0.8);
    tall_doors(f, &p.cut([a, mid - half]), own, deep);
    tall_doors(f, &p.cut([mid + half, b]), own, deep);
    display(f, &p.cut([mid - half, mid + half]), own, deep);
}

/// Doors in pairs, each pair with its two handles side by side.
fn tall_doors(f: &mut Fitter, p: &Place, own: &Palette, deep: f32) {
    let (high, n) = (f.high, count(p.long(), 0.55));
    let inner = [p.u[0] + 0.02, p.u[1] - 0.02];
    f.put(p, p.u, [WALL, deep - 0.05], [0., 0.08], DARK);
    f.put(p, p.u, [WALL, deep - 0.03], [0.08, high + 0.01], own.wood);
    f.put(p, inner, [WALL, deep - 0.02], [0.09, high - 0.05], DARK);
    for (i, u) in fields(p.u, n, 0.01).enumerate() {
        f.put(p, u, [WALL, deep], [0.09, high - 0.05], own.front);
        let bar = if i % 2 == 0 && i + 1 < n {
            [u[1] - 0.05, u[1] - 0.03]
        } else {
            [u[0] + 0.03, u[0] + 0.05]
        };
        f.put(p, bar, [deep, deep + 0.02], [0.90, 1.50], DARK);
    }
}

/// Three drawers under a slab of stone, and shelves with a few low boxes.
fn display(f: &mut Fitter, p: &Place, own: &Palette, deep: f32) {
    let (high, over) = (f.high, 2.40);
    f.put(p, p.u, [WALL, deep - 0.05], [0., 0.08], DARK);
    f.put(p, p.u, [WALL, deep - 0.02], [0.08, 0.88], DARK);
    for z in [[0.09, 0.34], [0.35, 0.60], [0.61, 0.87]] {
        f.put(p, p.u, [WALL, deep], z, own.front);
    }
    f.put(p, p.u, [WALL, deep], [0.88, 0.92], own.top);
    f.put(p, p.u, [WALL, 0.03], [0.92, over], own.stone);
    f.put(p, p.u, [WALL, deep], [over, high + 0.01], own.front);
    for z in [1.40, 1.90] {
        f.put(p, p.u, [WALL, 0.40], [z, z + 0.03], own.board);
        for u in fields([p.u[0] + 0.06, p.u[1] - 0.06], 2, 0.12) {
            let stuff = [WHITE, CUSHION, TRAVERTINE][f.pick(3)];
            let tall = [0.10, 0.14][f.pick(2)];
            f.put(p, u, [0.08, 0.34], [z + 0.03, z + 0.03 + tall], stuff);
        }
    }
    vase(f, p, (p.u[0] + p.u[1]) * 0.5, 0.50, 0.92, 0.42);
}

pub(super) fn dressing(f: &mut Fitter) {
    let own = Palette {
        wood: WOOD,
        board: PLANK,
        front: WOOD,
        ..palette(f.style)
    };
    coffers(f, WHITE_BOARD, 6.);
    let mut n = 0;
    for edge in by_length(f, 0.60) {
        for p in f.free(edge, 0.60, [0., f.high]) {
            if p.long() < 1.0 || n >= 4 {
                continue;
            }
            n += 1;
            closets(f, &p, &own);
            if n == 1 {
                for wide in [3., 2.4, 1.8] {
                    if let Some(at) = f.island(&p, [wide, 1.0], 1.8) {
                        chest(f, &at, &own, 1.8, 1.0);
                        break;
                    }
                }
            }
        }
    }
}

/// An island of drawers on both sides under a slab of stone.
fn chest(f: &mut Fitter, p: &Place, own: &Palette, from: f32, deep: f32) {
    let (u, to) = (p.u, from + deep);
    f.stop(p, u, [from, to], [0., 0.92]);
    f.put(
        p,
        [u[0] + 0.06, u[1] - 0.06],
        [from + 0.06, to - 0.06],
        [0., 0.08],
        DARK,
    );
    f.put(
        p,
        [u[0] + 0.02, u[1] - 0.02],
        [from + 0.04, to - 0.04],
        [0.08, 0.88],
        own.wood,
    );
    f.put(p, u, [from, to], [0.88, 0.92], own.top);
    for u in fields([u[0] + 0.02, u[1] - 0.02], count(p.long(), 0.6), 0.01) {
        for z in [[0.09, 0.34], [0.35, 0.60], [0.61, 0.865]] {
            f.put(p, u, [from + 0.02, to - 0.02], z, own.front);
        }
    }
}

/// A tub cut from stone on a step, before a slab as high as the room.
fn tub(f: &mut Fitter, p: &Place, own: &Palette) {
    let mid = (p.u[0] + p.u[1]) * 0.5;
    let wide = p.long().min(3.6);
    let step = [mid - wide * 0.5, mid + wide * 0.5];
    f.stop(p, step, [WALL, 1.80], [0., 0.16]);
    f.put(p, step, [WALL, 1.80], [0., 0.16], own.top);
    f.put(p, step, [WALL, 0.03], [0.16, f.high], own.stone);
    let (u, d) = ([mid - 1., mid + 1.], [0.35, 1.45]);
    let (low, high, edge) = (0.16, 0.76, 0.09);
    f.stop(p, u, d, [0., high]);
    let inner = [u[0] + edge, u[1] - edge];
    for u in [[u[0], inner[0]], [inner[1], u[1]]] {
        f.put(p, u, d, [low, high], WHITE);
    }
    for d in [[d[0], d[0] + edge], [d[1] - edge, d[1]]] {
        f.put(p, inner, d, [low, high], WHITE);
    }
    f.put(
        p,
        inner,
        [d[0] + edge, d[1] - edge],
        [low, low + 0.10],
        WHITE,
    );
    // The tap stands on the step, on the side of the wall.
    let tap = [mid - 0.02, mid + 0.02];
    f.put(p, tap, [0.22, 0.26], [low, 1.02], DARK);
    f.put(p, tap, [0.26, 0.56], [0.98, 1.02], DARK);
}

/// A floating washstand for two before a wall of stone.
fn washstand(f: &mut Fitter, p: &Place, own: &Palette) {
    let u = p.u;
    f.stop(p, u, [WALL, 0.55], [0.3, 0.88]);
    f.put(p, u, [WALL, 0.02], [0., f.high], own.stone);
    f.put(p, u, [WALL, 0.50], [0.36, 0.76], own.wood);
    for u in fields(u, count(p.long(), 0.8), 0.01) {
        f.put(p, u, [WALL, 0.52], [0.37, 0.745], own.wood);
    }
    f.put(p, u, [WALL, 0.55], [0.76, 0.82], own.top);
    for u in fields(u, 2, 0.) {
        let mid = (u[0] + u[1]) * 0.5;
        // Four sides and a bottom.
        let (u, d, z) = ([mid - 0.28, mid + 0.28], [0.12, 0.48], [0.82, 0.95]);
        for u in [[u[0], u[0] + 0.02], [u[1] - 0.02, u[1]]] {
            f.put(p, u, d, z, WHITE);
        }
        let inner = [u[0] + 0.02, u[1] - 0.02];
        for d in [[d[0], d[0] + 0.02], [d[1] - 0.02, d[1]]] {
            f.put(p, inner, d, z, WHITE);
        }
        f.put(p, inner, [d[0] + 0.02, d[1] - 0.02], [0.82, 0.84], WHITE);
        f.put(
            p,
            [mid - 0.015, mid + 0.015],
            [WALL, 0.25],
            [1.06, 1.09],
            DARK,
        );
    }
    let shelf = [u[0] + 0.1, u[1] - 0.1];
    f.put(p, shelf, [WALL, 0.16], [1.30, 1.33], own.board);
    for u in fields(shelf, count(p.long(), 0.7), 0.2) {
        if f.pick(3) > 0 {
            vase(f, p, (u[0] + u[1]) * 0.5, 0.16, 1.33, 0.36);
        }
    }
}

/// A shower behind a screen of stone, open at one end.
fn shower(f: &mut Fitter, p: &Place, own: &Palette) {
    let u = [p.u[0], p.u[0] + 1.6];
    f.put(p, u, [WALL, 0.02], [0., f.high], own.stone);
    f.put(p, u, [WALL, 1.20], [0., 0.03], DARK);
    let screen = [u[1], u[1] + 0.10];
    f.stop(p, screen, [WALL, 1.20], [0., 2.3]);
    f.put(p, screen, [WALL, 1.20], [0., 2.3], own.stone);
    let mid = (u[0] + u[1]) * 0.5;
    f.put(p, [mid - 0.02, mid + 0.02], [WALL, 0.05], [1., 2.45], DARK);
    f.put(
        p,
        [mid - 0.02, mid + 0.02],
        [0.05, 0.60],
        [2.41, 2.45],
        DARK,
    );
    f.put(
        p,
        [mid - 0.17, mid + 0.17],
        [0.43, 0.77],
        [2.38, 2.41],
        DARK,
    );
}

pub(super) fn bathroom(f: &mut Fitter) {
    let own = palette(f.style);
    coffers(f, WHITE_BOARD, 6.);
    if let Some(p) = best(f, 1.80, 2.6, |_| 1.) {
        tub(f, &p, &own);
    }
    if let Some(p) = best(f, 0.60, 1.6, |_| 1.) {
        washstand(f, &p.at_most(3.2), &own);
    }
    if let Some(p) = best(f, 1.30, 1.9, |_| 1.) {
        shower(f, &p, &own);
    }
    all_panelled(f, None, 1.6, own.stone, own.top);
}

// Bar.

/// Bottles which lie in a grid of boards, with their ends to the room.
fn rack(f: &mut Fitter, p: &Place, own: &Palette, [low, high]: Range, deep: f32) {
    let [n, rows] = [p.long(), high - low].map(|v| count(v, 0.22));
    f.put(p, p.u, [WALL, 0.02], [low, high], DARK);
    let step = p.long() / n as f32;
    for i in 0..=n {
        let mid = p.u[0] + step * i as f32;
        let mid = mid.clamp(p.u[0] + 0.01, p.u[1] - 0.01);
        f.put(
            p,
            [mid - 0.01, mid + 0.01],
            [WALL, deep],
            [low, high],
            own.wood,
        );
    }
    for z in fields([low, high], rows, 0.) {
        f.put(
            p,
            p.u,
            [WALL, deep - 0.01],
            [z[0] - 0.01, z[0] + 0.01],
            own.board,
        );
        for u in fields(p.u, n, 0.) {
            let glass = match f.pick(10) {
                0..=5 => DARK,
                6 | 7 => Stuff::up(Look::Walnut, 0.3),
                8 => Stuff::up(Look::Pale, 0.3),
                _ => continue,
            };
            let mid = (u[0] + u[1]) * 0.5;
            let by = 0.04;
            let z = [z[0] + 0.01, z[0] + 0.01 + 2. * by];
            f.put(p, [mid - by, mid + by], [WALL, deep - 0.05], z, glass);
        }
    }
}

/// Standing bottles between two places on a board.
fn bottles(f: &mut Fitter, p: &Place, u: Range, deep: f32, low: f32) {
    for u in fields(u, count(u[1] - u[0], 0.16), 0.) {
        let glass = [
            DARK,
            Stuff::up(Look::Walnut, 0.3),
            Stuff::up(Look::Pale, 0.3),
            DARK,
        ];
        let glass = glass[f.pick(4)];
        let tall = [0.18, 0.21, 0.24][f.pick(3)];
        let ([mid, d], by) = ([(u[0] + u[1]) * 0.5, deep * 0.5], 0.04);
        let part = |f: &mut Fitter, by: f32, z: Range| {
            f.put(p, [mid - by, mid + by], [d - by, d + by], z, glass);
        };
        part(f, by, [low, low + tall]);
        part(f, 0.015, [low + tall, low + tall + 0.09]);
    }
}

/// Cupboards with a slab of stone, racks for wine over them and shelves for
/// what stands before a wall of stone between the racks.
fn wine_wall(f: &mut Fitter, p: &Place, own: &Palette) {
    let ([a, b], high, deep) = (p.u, f.high, 0.36);
    let head = high - 0.14;
    f.stop(p, p.u, [WALL, 0.50], [0., high]);
    f.put(p, p.u, [WALL, 0.42], [0., 0.08], DARK);
    f.put(p, p.u, [WALL, 0.48], [0.08, 0.90], own.wood);
    f.put(p, p.u, [WALL, 0.53], [0.90, 0.94], own.top);
    f.put(p, p.u, [WALL, deep + 0.04], [head, high + 0.01], own.board);
    for u in fields(p.u, count(p.long(), 0.6), 0.01) {
        f.put(p, u, [WALL, 0.50], [0.09, 0.885], own.wood);
    }
    let mid = (a + b) * 0.5;
    let wide = (p.long() * 0.4).clamp(1.2, 2.4);
    let between = [mid - wide * 0.5, mid + wide * 0.5];
    for u in [[a, between[0]], [between[1], b]] {
        rack(f, &p.cut(u), own, [0.94, head], deep);
    }
    f.put(p, between, [WALL, 0.02], [0.94, head], own.stone);
    for z in [1.45, 1.95, 2.45] {
        f.put(p, between, [WALL, 0.26], [z, z + 0.03], own.board);
        bottles(f, p, between, 0.26, z + 0.03);
    }
}

pub(super) fn bar(f: &mut Fitter) {
    let own = palette(f.style);
    coffers(f, own.board, 3.);
    if let Some(p) = best(f, 0.55, 2.4, |_| 1.) {
        wine_wall(f, &p.at_most(7.2), &own);
    }
    let feature = f.feature;
    if let Some(edge) = feature {
        panelled(f, edge, 0.9, own.wood, own.board);
    }
    all_panelled(f, feature, 1.1, CLOTH, own.board);
}

// Cinema.

/// Cloth in frames of wood over a low wall of panels, all around the room.
pub(super) fn cinema(f: &mut Fitter) {
    let own = palette(f.style);
    coffers(f, PLANK, 4.);
    let (high, low) = (f.high, 0.86);
    let wood = [own.wood, WOOD][usize::from(own.wood == WHITE)];
    for edge in EDGES {
        for p in f.thin(edge, PANEL, [0., high]) {
            if p.long() < 0.4 {
                continue;
            }
            f.put(&p, p.u, [WALL, 0.01], [0., high], DARK);
            f.put(&p, p.u, [WALL, PANEL], [0., 0.12], PLANK);
            f.put(&p, p.u, [WALL, PANEL], [low, low + 0.06], PLANK);
            f.put(&p, p.u, [WALL, PANEL], [high - 0.40, high + 0.01], PLANK);
            for u in fields(p.u, count(p.long(), 1.2), 0.) {
                let inner = [u[0] + 0.05, u[1] - 0.05];
                f.put(
                    &p,
                    [u[0] + 0.01, u[1] - 0.01],
                    [WALL, PANEL],
                    [0.13, low - 0.01],
                    wood,
                );
                f.put(
                    &p,
                    inner,
                    [WALL, PANEL - 0.005],
                    [low + 0.07, high - 0.41],
                    CUSHION,
                );
            }
        }
    }
}

// Vault.

/// Rows of small doors, each with a lock.
fn deposits(f: &mut Fitter, p: &Place, own: &Palette) {
    let (high, deep) = (f.high, 0.40);
    f.stop(p, p.u, [WALL, deep], [0., high]);
    f.put(p, p.u, [WALL, deep - 0.02], [0., high + 0.01], DARK);
    let rows = fields([0.15, high - 0.12], count(high - 0.27, 0.36), 0.02);
    for z in rows {
        for u in fields(p.u, count(p.long(), 0.60), 0.02) {
            f.put(p, u, [WALL, deep], z, WHITE);
            let at = [u[1] - 0.11, u[1] - 0.06];
            let mid = (z[0] + z[1]) * 0.5;
            f.put(p, at, [deep, deep + 0.01], [mid - 0.025, mid + 0.025], DARK);
        }
    }
    // Something to hold on to: a ledge of stone at the height of a hand.
    f.put(p, p.u, [deep, deep + 0.03], [0.02, 0.12], own.top);
}

pub(super) fn vault(f: &mut Fitter) {
    let own = palette(f.style);
    coffers(f, DARK, 3.);
    let mut n = 0;
    for edge in by_length(f, 0.45) {
        for p in f.free(edge, 0.45, [0., f.high]) {
            if p.long() < 1.2 || n >= 3 {
                continue;
            }
            n += 1;
            let p = p.at_most(6.4);
            deposits(f, &p, &own);
            if n == 1 {
                for wide in [2.8, 2.] {
                    if let Some(at) = f.island(&p, [wide, 1.0], 2.) {
                        chest(f, &at, &own, 2., 1.0);
                        break;
                    }
                }
            }
        }
    }
}

// Rooms for work, meals and sport.

pub(super) fn study(f: &mut Fitter) {
    let own = palette(f.style);
    coffers(f, own.board, 3.);
    let feature = f.feature;
    let worth = |e: Edge| f32::from(u8::from(Some(e) != feature));
    if let Some(p) = best(f, CUPBOARD + 0.12, 1.6, worth) {
        bookcase(f, &p.at_most(8.4), &own);
    }
    all_panelled(f, None, 1.1, own.wood, own.board);
}

/// A long sideboard which hangs before a slab of stone.
fn sideboard(f: &mut Fitter, p: &Place, own: &Palette) {
    let (u, high) = (p.u, f.high);
    f.stop(p, u, [WALL, 0.50], [0., 0.86]);
    let slab = [u[0] - 0.3, u[1] + 0.3];
    f.put(p, slab, [WALL, PANEL + 0.01], [0., high], own.stone);
    f.put(p, u, [WALL, 0.48], [0.28, 0.80], own.wood);
    for u in fields(u, count(p.long(), 0.7), 0.01) {
        f.put(p, u, [WALL, 0.50], [0.29, 0.79], own.wood);
    }
    f.put(p, u, [WALL, 0.52], [0.80, 0.84], own.top);
    for u in fields(u, count(p.long(), 1.2), 0.3) {
        vase(f, p, (u[0] + u[1]) * 0.5, 0.40, 0.84, 0.46);
    }
}

pub(super) fn dining(f: &mut Fitter) {
    let own = palette(f.style);
    coffers(f, WHITE_BOARD, 3.);
    if let Some(p) = best(f, 0.55, 2.6, |_| 1.) {
        sideboard(f, &p.at_most((p.long() - 0.6).min(4.8)), &own);
    }
    all_panelled(f, None, 1.2, WHITE, WHITE_BOARD);
}

/// Bars of wood on a wall, and a long seat beside them.
pub(super) fn gym(f: &mut Fitter) {
    let own = palette(f.style);
    coffers(f, WHITE_BOARD, 4.);
    if let Some(p) = best(f, 0.55, 2.6, |_| 1.) {
        let p = p.at_most(7.2);
        let mid = (p.u[0] + p.u[1]) * 0.5;
        let half = (p.long() * 0.5).min(2.);
        let bars = p.cut([mid - half, mid + half]);
        let n = count(bars.long(), 1.);
        f.stop(&bars, bars.u, [WALL, 0.14], [0., 2.6]);
        let step = bars.long() / n as f32;
        for i in 0..=n {
            let at = bars.u[0] + step * i as f32;
            let at = at.clamp(bars.u[0] + 0.02, bars.u[1] - 0.02);
            f.put(
                &bars,
                [at - 0.02, at + 0.02],
                [WALL, 0.12],
                [0., 2.6],
                own.wood,
            );
        }
        for i in 1..=14 {
            let z = 0.18 * i as f32;
            f.put(
                &bars,
                bars.u,
                [0.075, 0.105],
                [z - 0.015, z + 0.015],
                own.board,
            );
        }
        for u in [[p.u[0], bars.u[0] - 0.2], [bars.u[1] + 0.2, p.u[1]]] {
            if u[1] - u[0] > 0.8 {
                bench(f, &p.cut(u), &own);
            }
        }
    }
}

/// A low bench of stone and wood with a cushion.
pub(super) fn bench(f: &mut Fitter, p: &Place, own: &Palette) {
    let u = p.u;
    f.stop(p, u, [WALL, 0.50], [0., 0.46]);
    f.put(p, u, [WALL, 0.42], [0., 0.10], DARK);
    f.put(p, u, [WALL, 0.50], [0.10, 0.40], own.wood);
    f.put(
        p,
        [u[0] + 0.03, u[1] - 0.03],
        [0.02, 0.52],
        [0.40, 0.48],
        CUSHION,
    );
}

// Halls.

/// A block of stone with a tall vase on it.
fn plinth(f: &mut Fitter, p: &Place, u: f32, own: &Palette) {
    let (u, d) = ([u - 0.22, u + 0.22], [0.10, 0.54]);
    f.stop(p, u, d, [0., 1.1]);
    f.put(p, u, d, [0.04, 1.], own.top);
    let inset = [0.03, -0.03];
    let [iu, id] = [u, d].map(|v| std::array::from_fn(|i| v[i] + inset[i]));
    f.put(p, iu, id, [0., 0.04], DARK);
    vase(f, p, (u[0] + u[1]) * 0.5, 0.64, 1., 0.46);
}

/// Panels on all walls, and on the long free ones a bench between two plinths
/// before a slab of stone.
pub(super) fn hall(f: &mut Fitter) {
    let own = palette(f.style);
    coffers(f, WHITE_BOARD, 3.6);
    all_panelled(f, None, 1.2, own.front, own.board);
    let mut n = 0;
    for edge in by_length(f, 0.60) {
        for p in f.free(edge, 0.60, [0., f.high]) {
            // One group for every 7 m, and three in a hall.
            let groups = (p.long() / 7.).round() as usize;
            for u in fields(p.u, groups.max(1), 0.) {
                if u[1] - u[0] < 3.4 || n >= 3 {
                    continue;
                }
                n += 1;
                let mid = (u[0] + u[1]) * 0.5;
                let slab = [mid - 1.7, mid + 1.7];
                f.put(&p, slab, [WALL, PANEL + 0.01], [0., f.high], own.stone);
                bench(f, &p.cut([mid - 0.9, mid + 0.9]), &own);
                for side in [-1.35, 1.35] {
                    plinth(f, &p, mid + side, &own);
                }
            }
        }
    }
}
