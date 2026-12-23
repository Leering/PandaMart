//! What is built into the rooms of each kind, piece by piece. Where it goes and
//! what it must keep free is in shopmansionbuiltin.rs.
//!
//! Every part has a side of 5 mm at least, and all of them are whole steps of
//! that. A piece begins in its wall (`WALL`), so nothing shows between them.
use super::super::mansionplan::{RoomKind, edit::Edge};
use super::super::onemodel::mesh::Look;
use super::builtin::{Fitter, Place, Range, Stuff, WALL};
use super::cabinet;
use super::choice::Style;

/// What the built-ins of one style are made of. A picture of wood or stone at
/// scale 1.2 is as high as a room, and so is one of the veined marble at 3.6.
/// The wood is that of the timber, a warm brown. The walnut of the walls is
/// nearly black in the light of a room.
#[derive(Clone, Copy)]
pub(super) struct Palette {
    /// Upright boards, and boards which run along the wall.
    pub wood: Stuff,
    pub board: Stuff,
    /// Doors and drawers of a kitchen, and those of its island.
    pub front: Stuff,
    pub island: Stuff,
    /// Slabs as high as the room, and tops.
    pub stone: Stuff,
    pub top: Stuff,
    /// The hood of a kitchen.
    pub hood: Stuff,
}

/// Boards of 74 mm which stand upright, and some which run along the wall. In
/// the picture of the timber they lie.
pub(super) const WOOD: Stuff = Stuff::lying(Look::Timber, 0.5);
pub(super) const PLANK: Stuff = Stuff::up(Look::Timber, 0.5);
pub(super) const WHITE: Stuff = Stuff::up(Look::White, 4.);
pub(super) const WHITE_BOARD: Stuff = Stuff::lying(Look::White, 4.);
const VEINED: Stuff = Stuff::lying(Look::Veined, 3.6);
pub(super) const TRAVERTINE: Stuff = Stuff::up(Look::Pale, 1.2);
/// Cloth of a seat.
pub(super) const CUSHION: Stuff = Stuff::lying(Look::Cloth, 0.3);
/// Plinths, ovens and the inside of a fireplace.
pub(super) const DARK: Stuff = Stuff::up(Look::Grey, 0.5);

pub(super) fn palette(style: Style) -> Palette {
    let warm = Palette {
        wood: WOOD,
        board: PLANK,
        front: WOOD,
        island: WOOD,
        stone: VEINED,
        top: VEINED,
        hood: WHITE,
    };
    match style {
        Style::WarmModern => warm,
        Style::LightMarble => Palette {
            wood: WHITE,
            board: WHITE_BOARD,
            front: WHITE,
            ..warm
        },
        // Pale stone between walls of dark stone.
        Style::DarkClub => Palette {
            stone: TRAVERTINE,
            hood: Stuff::up(Look::Pale, 1.2),
            ..warm
        },
        Style::Classic => Palette {
            front: WHITE,
            ..warm
        },
    }
}

/// Builds in what a room of this kind has.
pub(super) fn fit(f: &mut Fitter) {
    let Some(kind) = f.kind else {
        return cabinet::hall(f);
    };
    match kind {
        RoomKind::Library => library(f),
        RoomKind::Kitchen => kitchen(f),
        RoomKind::Living => living(f),
        RoomKind::Bedroom => cabinet::bedroom(f),
        RoomKind::Bathroom => cabinet::bathroom(f),
        RoomKind::Dressing => cabinet::dressing(f),
        RoomKind::Bar => cabinet::bar(f),
        RoomKind::Cinema => cabinet::cinema(f),
        RoomKind::Vault => cabinet::vault(f),
        RoomKind::Study => cabinet::study(f),
        RoomKind::Dining => cabinet::dining(f),
        RoomKind::Gym => cabinet::gym(f),
        // The tank has its wall.
        RoomKind::Aquarium => cabinet::coffers(f, WHITE_BOARD, 4.),
        // It is wanted empty.
        RoomKind::Empty => {}
    }
}

pub(super) const EDGES: [Edge; 4] = [Edge::Rear, Edge::Front, Edge::Left, Edge::Right];

fn opposite(edge: Edge) -> Edge {
    match edge {
        Edge::Front => Edge::Rear,
        Edge::Rear => Edge::Front,
        Edge::Left => Edge::Right,
        Edge::Right => Edge::Left,
    }
}

/// The best place for a piece this deep and at least this wide. `worth` is the
/// weight of a metre on each wall.
pub(super) fn best(
    f: &Fitter,
    deep: f32,
    least: f32,
    worth: impl Fn(Edge) -> f32,
) -> Option<Place> {
    let all = EDGES
        .iter()
        .filter_map(|&e| Some((worth(e), *f.free(e, deep, [0., f.high]).first()?)));
    let all = all.filter(|(w, p)| p.long() >= least && *w > 0.);
    let best = all.max_by(|a, b| (a.0 * a.1.long()).total_cmp(&(b.0 * b.1.long())));
    best.map(|b| b.1)
}

/// The walls with the longest free place for something this deep first.
pub(super) fn by_length(f: &Fitter, deep: f32) -> [Edge; 4] {
    let mut all = EDGES.map(|e| {
        let places = f.free(e, deep, [0., f.high]);
        (places.first().map_or(0., Place::long), e)
    });
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    all.map(|a| a.1)
}

/// `n` equal fields of a range, each with half of `gap` less at both sides.
pub(super) fn fields([a, b]: Range, n: usize, gap: f32) -> impl Iterator<Item = Range> {
    let wide = (b - a) / n as f32;
    let at = move |i: usize| a + wide * i as f32;
    (0..n).map(move |i| [at(i) + gap * 0.5, at(i + 1) - gap * 0.5])
}

pub(super) fn count(long: f32, wide: f32) -> usize {
    (long / wide).round().max(1.) as usize
}

// Bookcases.

/// Depth of the cupboards below and of the shelves over them.
pub(super) const CUPBOARD: f32 = 0.40;
const SHELF: f32 = 0.32;
const DESK: f32 = 0.75;
/// Boards and posts.
const BOARD: f32 = 0.04;
const POST: f32 = 0.05;

/// Spines of books, pale and grey before the brown shelves, and a few dark
/// ones. The veins of the stones look like thin volumes.
const SPINES: [Stuff; 8] = [
    Stuff::up(Look::Pale, 0.3),
    Stuff::up(Look::White, 1.5),
    Stuff::up(Look::Grey, 0.3),
    Stuff::up(Look::Pale, 0.3),
    Stuff::up(Look::Walnut, 0.3),
    Stuff::up(Look::White, 1.5),
    Stuff::up(Look::Grey, 0.3),
    Stuff::up(Look::Pale, 0.3),
];

/// Books between two posts and two boards, with their spines up to `front`.
fn books(f: &mut Fitter, p: &Place, [a, b]: Range, [low, high]: Range, front: f32) {
    let (mut x, end, room) = (a + 0.01, b - 0.01, high - low);
    // Of the width: books, then something else or nothing.
    let kind = f.pick(9);
    let full = match kind {
        0..=4 => end,
        5 | 6 => a + (b - a) * 0.7,
        _ => a + (b - a) * 0.45,
    };
    while full - x > 0.1 {
        let wide = [0.10, 0.13, 0.16, 0.20, 0.26][f.pick(5)];
        let mut to = x + wide;
        // No gap which is narrower than a book.
        if full - to < 0.1 {
            to = full;
        }
        let tall = room * [0.62, 0.70, 0.76, 0.82, 0.88][f.pick(5)];
        let back = [0.02, 0.03, 0.05][f.pick(3)];
        let spine = SPINES[f.pick(SPINES.len())];
        f.put(p, [x, to], [WALL, front - back], [low, low + tall], spine);
        x = to;
    }
    if end - x < 0.3 {
        return;
    }
    let mid = (x + end) * 0.5;
    if kind > 6 {
        vase(f, p, mid, front, low, room);
        return;
    }
    // A few which lie on each other.
    let mut z = low;
    for wide in [0.24, 0.20, 0.17] {
        let spine = SPINES[f.pick(SPINES.len())];
        let u = [mid - wide * 0.5, mid + wide * 0.5];
        f.put(p, u, [0.05, front - 0.04], [z, z + 0.04], spine);
        z += 0.04;
    }
}

pub(super) fn vase(f: &mut Fitter, p: &Place, u: f32, front: f32, low: f32, room: f32) {
    let stone = [
        WHITE,
        Stuff::up(Look::Grey, 0.3),
        Stuff::up(Look::Pale, 0.3),
    ][f.pick(3)];
    let (tall, d) = ((room * 0.7).min(0.32), front * 0.5);
    let mut part = |by: f32, z: Range| {
        let z = z.map(|z| low + tall * z);
        f.put(p, [u - by, u + by], [d - by, d + by], z, stone);
    };
    part(0.07, [0., 0.7]);
    part(0.03, [0.7, 0.9]);
    part(0.045, [0.9, 1.]);
}

/// Doors before a body which reaches to `deep`, two for each field.
fn doors(f: &mut Fitter, p: &Place, u: Range, deep: f32, z: Range, stuff: Stuff) {
    for u in fields(u, 2, 0.01) {
        f.put(p, u, [WALL, deep + 0.02], z, stuff);
    }
}

/// From the floor to the ceiling: cupboards, a desk of stone, and shelves with
/// books.
pub(super) fn bookcase(f: &mut Fitter, p: &Place, own: &Palette) {
    let (high, all) = (f.high, p.u);
    let n = count(p.long(), 1.05);
    let head = high - 0.14;
    f.stop(p, all, [WALL, CUPBOARD + 0.02], [0., high]);
    f.put(p, all, [WALL, CUPBOARD - 0.05], [0., 0.08], DARK);
    f.put(p, all, [WALL, CUPBOARD], [0.08, DESK], own.wood);
    f.put(
        p,
        all,
        [WALL, CUPBOARD + 0.05],
        [DESK, DESK + BOARD],
        own.top,
    );
    f.put(p, all, [WALL, SHELF + 0.04], [head, high + 0.01], own.board);
    for u in fields(all, n, 0.01) {
        doors(f, p, u, CUPBOARD, [0.09, DESK - 0.015], own.wood);
    }
    f.put(p, all, [WALL, 0.01], [DESK, head], own.wood);
    let step = (all[1] - all[0]) / n as f32;
    for i in 0..=n {
        let mid = all[0] + step * i as f32;
        let mid = mid.clamp(all[0] + POST * 0.5, all[1] - POST * 0.5);
        let u = [mid - POST * 0.5, mid + POST * 0.5];
        f.put(p, u, [WALL, SHELF], [DESK + BOARD, head], own.wood);
    }
    let rows = 6;
    let low = DESK + BOARD;
    let row = (head - low) / rows as f32;
    for r in 0..rows {
        let z = low + row * r as f32;
        if r > 0 {
            f.put(p, all, [WALL, SHELF - 0.02], [z - BOARD, z], own.board);
        }
        for u in fields(all, n, POST) {
            books(f, p, u, [z, z + row - BOARD], SHELF - 0.04);
        }
    }
}

/// A ladder on a rail before the shelves.
fn ladder(f: &mut Fitter, p: &Place, own: &Palette) {
    let deep = CUPBOARD + 0.06;
    let rail = 2.52;
    f.put(p, p.u, [SHELF, SHELF + 0.03], [rail, rail + 0.03], DARK);
    let mid = p.u[0] + 0.72;
    for side in [-0.21, 0.21] {
        let u = [mid + side - 0.02, mid + side + 0.02];
        f.put(p, u, [deep, deep + 0.03], [0.02, rail + 0.35], own.wood);
        f.put(p, u, [SHELF + 0.03, deep], [rail, rail + 0.03], DARK);
    }
    for i in 1..=8 {
        let z = 0.02 + 0.31 * i as f32;
        let u = [mid - 0.19, mid + 0.19];
        f.put(p, u, [deep + 0.005, deep + 0.025], [z, z + 0.03], own.board);
    }
}

/// A seat between two bookcases, with a slab of stone behind it.
fn alcove(f: &mut Fitter, p: &Place, own: &Palette) {
    let (high, all) = (f.high, p.u);
    f.stop(p, all, [WALL, 0.55], [0., 0.46]);
    f.put(p, all, [WALL, 0.02], [0.4, high - 0.3], own.stone);
    f.put(
        p,
        all,
        [WALL, SHELF + 0.04],
        [high - 0.3, high + 0.01],
        own.board,
    );
    f.put(p, all, [WALL, 0.50], [0., 0.08], DARK);
    f.put(p, all, [WALL, 0.55], [0.08, 0.40], own.wood);
    let seat = [all[0] + 0.03, all[1] - 0.03];
    f.put(p, seat, [0.05, 0.57], [0.40, 0.48], CUSHION);
}

fn library(f: &mut Fitter) {
    let own = palette(f.style);
    cabinet::coffers(f, own.board, 3.);
    let deep = CUPBOARD + 0.12;
    let mut first = true;
    // The longest wall comes first, for the seat and the ladder.
    for edge in by_length(f, deep) {
        for p in f.free(edge, deep, [0., f.high]) {
            if p.long() < 1.1 {
                continue;
            }
            if !first || p.long() < 5.4 {
                bookcase(f, &p, &own);
                if first {
                    ladder(f, &p, &own);
                }
            } else {
                let mid = (p.u[0] + p.u[1]) * 0.5;
                let seat = [mid - 1.1, mid + 1.1];
                let [left, right] = [[p.u[0], seat[0]], [seat[1], p.u[1]]].map(|u| p.cut(u));
                bookcase(f, &left, &own);
                bookcase(f, &right, &own);
                alcove(f, &p.cut(seat), &own);
                ladder(f, &left, &own);
            }
            first = false;
        }
    }
}

// Kitchens.

const UNIT: f32 = 0.60;
const TALL: f32 = 0.65;
/// Bodies of the cupboards; their doors are 2 cm thick.
const BODY: f32 = 0.58;
const TOP: f32 = 0.94;
const SLAB: f32 = 0.04;

/// Cupboards as high as the room, one of them with two ovens.
fn tall(f: &mut Fitter, p: &Place, own: &Palette, ovens: bool) {
    let (high, n) = (f.high, count(p.long(), TALL));
    f.stop(p, p.u, [WALL, BODY + 0.02], [0., high]);
    f.put(p, p.u, [WALL, BODY - 0.05], [0., 0.10], DARK);
    f.put(p, p.u, [WALL, BODY], [0.10, high + 0.01], own.front);
    for (i, u) in fields(p.u, n, 0.01).enumerate() {
        let front = [WALL, BODY + 0.02];
        f.put(p, u, front, [2.31, high - 0.06], own.front);
        if !ovens || i > 0 {
            f.put(p, u, front, [0.11, 2.30], own.front);
            continue;
        }
        f.put(p, u, front, [0.11, 0.66], own.front);
        for z in [0.67, 1.14] {
            f.put(p, u, front, [z, z + 0.46], DARK);
            let bar = [u[0] + 0.05, u[1] - 0.05];
            let at = [z + 0.38, z + 0.40];
            f.put(p, bar, [BODY + 0.02, BODY + 0.05], at, WHITE);
        }
        f.put(p, u, front, [1.61, 2.30], own.front);
    }
}

/// Counter along the wall with a sink, a hob, a hood and a wall of stone.
fn counter(f: &mut Fitter, p: &Place, own: &Palette) {
    let [a, b] = p.u;
    let high = f.high;
    let n = count(p.long(), UNIT).max(3);
    let units: Vec<Range> = fields(p.u, n, 0.).collect();
    // The hob is in the middle of the wall, the sink left of it.
    let mid = (a + b) * 0.5;
    let sink = units[n / 5];
    let under = TOP - SLAB;
    f.stop(p, p.u, [WALL, BODY + 0.02], [0., TOP]);
    f.put(p, p.u, [WALL, BODY - 0.05], [0., 0.10], DARK);
    // The bowl of the sink is a hole in the body and in the slab.
    let bowl = [sink[0] + 0.05, sink[1] - 0.05];
    let (near, far, deep) = (0.12, 0.50, 0.72);
    for u in [[a, bowl[0]], [bowl[1], b]] {
        f.put(p, u, [WALL, BODY], [0.10, under], own.front);
        f.put(p, u, [WALL, BODY + 0.055], [under, TOP], own.top);
    }
    f.put(p, bowl, [WALL, BODY], [0.10, deep], own.front);
    f.put(
        p,
        bowl,
        [near - 0.02, far + 0.02],
        [deep, deep + 0.01],
        WHITE,
    );
    for d in [[WALL, near], [far, BODY]] {
        f.put(p, bowl, d, [deep, under], WHITE);
    }
    for d in [[WALL, near], [far, BODY + 0.055]] {
        f.put(p, bowl, d, [under, TOP], own.top);
    }
    let tap = (bowl[0] + bowl[1]) * 0.5;
    let tap = [tap - 0.015, tap + 0.015];
    f.put(p, tap, [0.05, 0.08], [TOP, TOP + 0.33], DARK);
    f.put(p, tap, [0.08, 0.27], [TOP + 0.30, TOP + 0.33], DARK);
    for (i, unit) in units.iter().enumerate() {
        let u = [unit[0] + 0.005, unit[1] - 0.005];
        let front = [WALL, BODY + 0.02];
        // Drawers under the hob and at every third place.
        let drawers = (unit[0] - 0.1..unit[1] + 0.1).contains(&mid) || i % 3 == 2;
        if drawers && i != n / 5 {
            for z in [[0.11, 0.38], [0.39, 0.66], [0.67, 0.88]] {
                f.put(p, u, front, z, own.front);
            }
        } else {
            f.put(p, u, front, [0.11, 0.88], own.front);
        }
    }
    f.put(p, p.u, [WALL, 0.02], [TOP, high], own.stone);
    f.put(
        p,
        [mid - 0.45, mid + 0.45],
        [0.06, 0.56],
        [TOP, TOP + 0.01],
        DARK,
    );
    f.put(
        p,
        [mid - 0.6, mid + 0.6],
        [WALL, 0.50],
        [1.75, 1.90],
        own.hood,
    );
    f.put(
        p,
        [mid - 0.4, mid + 0.4],
        [WALL, 0.36],
        [1.90, high + 0.01],
        own.hood,
    );
    for u in [[a + 0.12, mid - 0.75], [mid + 0.75, b - 0.12]] {
        if u[1] - u[0] < 0.6 {
            continue;
        }
        for z in [1.45, 1.90] {
            f.put(p, u, [WALL, 0.26], [z, z + BOARD], PLANK);
            for u in fields(u, count(u[1] - u[0], 0.45), 0.12) {
                dishes(f, p, u, z + BOARD);
            }
        }
    }
}

/// Bowls, plates or jars on an open shelf.
fn dishes(f: &mut Fitter, p: &Place, [a, b]: Range, low: f32) {
    let mid = (a + b) * 0.5;
    let stuff = [WHITE, Stuff::up(Look::Pale, 0.3), WHITE][f.pick(3)];
    match f.pick(4) {
        0 => {}
        1 => {
            for (by, z) in [(0.11, 0.), (0.105, 0.02), (0.10, 0.04)] {
                let z = [low + z, low + z + 0.02];
                f.put(p, [mid - by, mid + by], [0.13 - by, 0.13 + by], z, stuff);
            }
        }
        2 => {
            for by in [-0.08, 0.08] {
                let u = [mid + by - 0.05, mid + by + 0.05];
                f.put(p, u, [0.08, 0.18], [low, low + 0.17], stuff);
            }
        }
        _ => {
            let tall = low + 0.24;
            f.put(
                p,
                [mid - 0.06, mid + 0.06],
                [0.07, 0.19],
                [low, tall],
                stuff,
            );
        }
    }
}

/// A block of stone with cupboards towards the counter and place for knees on
/// the other side. `from` is where it begins.
fn island(f: &mut Fitter, p: &Place, own: &Palette, from: f32, deep: f32) {
    let [a, b] = p.u;
    let to = from + deep;
    let end = 0.06;
    f.stop(p, p.u, [from, to], [0., TOP]);
    f.put(p, p.u, [from, to], [TOP - 0.06, TOP], own.top);
    for u in [[a, a + end], [b - end, b]] {
        f.put(p, u, [from, to], [0., TOP - 0.06], own.stone);
    }
    let body = [a + end, b - end];
    f.put(p, body, [from + 0.08, to - 0.35], [0., 0.10], DARK);
    f.put(
        p,
        body,
        [from + 0.04, to - 0.30],
        [0.10, TOP - 0.06],
        own.island,
    );
    for u in fields(body, count(body[1] - body[0], UNIT), 0.01) {
        for z in [[0.11, 0.48], [0.49, TOP - 0.075]] {
            f.put(p, u, [from + 0.02, from + 0.04], z, own.island);
        }
    }
}

fn kitchen(f: &mut Fitter) {
    let own = palette(f.style);
    cabinet::coffers(f, WHITE_BOARD, 4.);
    let deep = BODY + 0.06;
    let Some(p) = best(f, deep, 2.4, |_| 1.) else {
        return;
    };
    // Longer than this it is a corridor of doors.
    let p = p.at_most(9.);
    let ([a, b], long) = (p.u, p.long());
    let ends = match long {
        l if l >= 6. => [2. * TALL; 2],
        l if l >= 3.8 => [2. * TALL, 0.],
        _ => [0.; 2],
    };
    for (u, ovens) in [([a, a + ends[0]], true), ([b - ends[1], b], false)] {
        if u[1] - u[0] > TALL {
            tall(f, &p.cut(u), &own, ovens);
        }
    }
    let run = p.cut([a + ends[0], b - ends[1]]);
    counter(f, &run, &own);
    let from = deep + 1.15;
    for wide in [3.6, 3., 2.4] {
        let size = [wide, 1.15];
        if wide < run.long()
            && let Some(at) = f.island(&run, size, from)
        {
            island(f, &at, &own, from, size[1]);
            break;
        }
    }
}

// Living rooms.

/// Height of the bench before the fire, and how far it stands out.
const BENCH: f32 = 0.42;
const HEARTH: f32 = 0.60;
const BREAST: f32 = 0.42;

/// A chimney breast of stone with a low, wide fire, a bench of the same stone
/// over the whole wall and shelves on both sides.
fn hearth(f: &mut Fitter, p: &Place, own: &Palette) {
    let ([a, b], high) = (p.u, f.high);
    let mid = (a + b) * 0.5;
    let mut wide = (p.long() * 0.36).clamp(1.8, 3.2);
    // Shelves are not worth it if they are narrower than this.
    if (p.long() - wide) * 0.5 < 0.7 {
        wide = p.long();
    }
    let breast = [mid - wide * 0.5, mid + wide * 0.5];
    f.stop(p, p.u, [WALL, HEARTH], [0., BENCH]);
    f.stop(p, breast, [WALL, BREAST], [0., high]);
    // The bench floats on a dark plinth.
    f.put(p, p.u, [WALL, HEARTH - 0.12], [0., BENCH - 0.12], DARK);
    f.put(p, p.u, [WALL, HEARTH], [BENCH - 0.12, BENCH], own.top);
    let fire = [mid - wide * 0.5 + 0.35, mid + wide * 0.5 - 0.35];
    let (low, over, back) = (BENCH + 0.08, BENCH + 0.60, 0.06);
    f.put(p, breast, [WALL, BREAST], [BENCH, low], own.stone);
    f.put(p, breast, [WALL, BREAST], [over, high + 0.01], own.stone);
    for u in [[breast[0], fire[0]], [fire[1], breast[1]]] {
        f.put(p, u, [WALL, BREAST], [low, over], own.stone);
    }
    // Its inside, behind the edge of the stone.
    let inner = BREAST - 0.05;
    f.put(p, fire, [WALL, back], [low, over], DARK);
    f.put(p, fire, [back, inner], [low, low + 0.02], DARK);
    f.put(p, fire, [back, inner], [over - 0.02, over], DARK);
    for u in [[fire[0], fire[0] + 0.02], [fire[1] - 0.02, fire[1]]] {
        f.put(p, u, [back, inner], [low + 0.02, over - 0.02], DARK);
    }
    let log = Stuff::lying(Look::Timber, 0.5);
    for (u, d, z) in [(-0.30, 0.12, 0.), (0.02, 0.21, 0.), (-0.14, 0.17, 0.09)] {
        let u = [mid + u - 0.02, mid + u + 0.34];
        let z = low + 0.02 + z;
        f.put(p, u, [d, d + 0.09], [z, z + 0.09], log);
    }
    if wide < p.long() {
        for u in [[a, breast[0]], [breast[1], b]] {
            niche(f, &p.cut(u), own);
        }
    }
}

/// Shelves over the bench before a panel of wood, with few things on them.
fn niche(f: &mut Fitter, p: &Place, own: &Palette) {
    let (high, n) = (f.high, count(p.long(), 1.4));
    let front = 0.30;
    let head = high - 0.12;
    f.stop(p, p.u, [WALL, front + 0.02], [0., high]);
    f.put(p, p.u, [WALL, 0.02], [BENCH, head], own.wood);
    f.put(p, p.u, [WALL, front + 0.02], [head, high + 0.01], own.board);
    let step = p.long() / n as f32;
    for i in 0..=n {
        let mid = p.u[0] + step * i as f32;
        let mid = mid.clamp(p.u[0] + POST * 0.5, p.u[1] - POST * 0.5);
        let u = [mid - POST * 0.5, mid + POST * 0.5];
        f.put(p, u, [WALL, front + 0.02], [BENCH, head], own.wood);
    }
    let rows = 5;
    let row = (head - BENCH) / rows as f32;
    for r in 0..rows {
        let z = BENCH + row * r as f32;
        if r > 0 {
            f.put(p, p.u, [WALL, front], [z - BOARD, z], own.board);
        }
        for u in fields(p.u, n, POST) {
            let mid = (u[0] + u[1]) * 0.5;
            let up = [z, z + row - BOARD];
            match f.pick(5) {
                0 | 1 => vase(f, p, mid, front, z, row - BOARD),
                2 => books(f, p, [u[0], mid], up, front - 0.03),
                3 => books(f, p, [mid, u[1]], up, front - 0.03),
                _ => {}
            }
        }
    }
}

fn living(f: &mut Fitter) {
    let own = palette(f.style);
    cabinet::coffers(f, WHITE_BOARD, 4.);
    // One looks at it from the sofa, which stands before the wall of the set.
    let feature = f.feature;
    let worth = |e: Edge| match feature {
        Some(w) if e == opposite(w) => 1.,
        Some(w) if e == w => 0.4,
        _ => 0.7,
    };
    if let Some(p) = best(f, HEARTH, 1.8, worth) {
        hearth(f, &p.at_most(9.), &own);
    }
    cabinet::all_panelled(f, None, 1.2, WHITE, WHITE_BOARD);
}
