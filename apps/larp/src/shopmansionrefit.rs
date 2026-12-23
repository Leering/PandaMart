//! Props which the inspected house uses out of their usual position. A
//! woven rug hangs on a wall, a floor lamp hangs from the ceiling and a
//! marble slab lies flat to finish a deck edge. All of them are visual
//! only. Each tag carries its own scale, so no rug or lamp that was put
//! down as furniture can match one.
use super::super::Role;
use super::super::mansionplan::reef;
use super::budget::Want;
use super::sheet::{self, Field, Look, Stone};
use super::{Extra, Plan, Shell, WALL_HEIGHT, furnish, jamb, mm3, style, world};

/// Plain matte weave in grey, IslandBuy 20261217-042238-010 frame 24147.
/// It has no colour of its own to speak of and takes that of the lamps.
pub(super) const WEAVE: &str = "mint_rug_raulhouseboat_01";
pub(super) const WEAVE_MIN: [f32; 3] = [-1.03662, -0.75610924, -0.0009750603];
pub(super) const WEAVE_MAX: [f32; 3] = [1.03662, 0.764761, 0.029785];
/// Length between the pale fringes, which stay out of sight.
pub(super) const WEAVE_PLAIN: f32 = 1.94;
/// Blue diamonds, 3 by 4 m.
const TAPESTRY: &str = "mint_rug_artisan_01a";
/// Pleated shade, black rod and brass foot. Upside down the foot becomes
/// the ceiling plate and the shade hangs over the table.
const PENDANT: &str = "prop_am_light_floor_club_shade_01a";
const PENDANT_HEIGHT: f32 = 1.7129858;
/// The 0.56 m shade becomes 0.61 m, over a table 1 m wide.
const PENDANT_SCALE: f32 = 1.09;
pub(super) const CEILING: f32 = 3.505;

// Tags count in hundredths from a base of their own.
const ACROSS: f32 = 20_000.;
const UPRIGHT: f32 = 30_000.;
const HANGING: f32 = 40_000.;
const FLAT: f32 = 50_000.;
/// Lies flat like the ledges, but is walked on and keeps its collision.
const STEP: f32 = 60_000.;
/// Stands as loaded, for the alternative street glass.
const PLAIN: f32 = 70_000.;
const SPAN: f32 = 2_000.;

/// Long side of the rug along the wall, facing `heading` like a display.
pub(super) fn across(scale: f32) -> f32 {
    ACROSS + (scale * 100.).round()
}

/// Long side of the rug up the wall. The pile faces its local -X.
pub(super) fn upright(scale: f32) -> f32 {
    UPRIGHT + (scale * 100.).round()
}

fn flat(scale: f32) -> f32 {
    FLAT + (scale * 100.).round()
}

/// Upright as loaded.
pub(super) fn plain(scale: f32) -> f32 {
    PLAIN + (scale * 100.).round()
}

/// The one finish which a player stands on.
pub(super) fn is_step(tilt: f32) -> bool {
    tilt > STEP && tilt < STEP + SPAN
}

/// Degrees about local X, Y and then Z, and the uniform scale. Each pose
/// turns about one horizontal axis only, so the order never matters.
pub(super) fn pose(tilt: f32, heading: f32) -> Option<([f32; 3], f32)> {
    let scale = |base: f32| {
        let n = tilt - base;
        (n > 0. && n < SPAN).then_some(n / 100.)
    };
    if let Some(k) = scale(ACROSS) {
        Some(([90., 0., heading], k))
    } else if let Some(k) = scale(UPRIGHT) {
        Some(([0., -90., heading], k))
    } else if let Some(k) = scale(HANGING) {
        Some(([180., 0., heading], k))
    } else if let Some(k) = scale(PLAIN) {
        Some(([0., 0., heading], k))
    } else {
        scale(FLAT)
            .or_else(|| scale(STEP))
            .map(|k| ([-90., 0., heading], k))
    }
}

/// Matte sheet behind one tank case, with its underside at `at`. `rim` is
/// the top of the glass over this storey's `base`.
pub(super) fn backdrop([x, y]: [f32; 2], heading: f32, case: f32, base: f32, rim: f32) -> Extra {
    let k = ((case + 0.02) / WEAVE_PLAIN * 100.).ceil() / 100.;
    let height = (WEAVE_MAX[1] - WEAVE_MIN[1]) * k;
    // Both long edges are uneven. Sink them into the decks, or a taller
    // sheet would show at the storey below.
    let top = (height - 0.40).max(rim + 0.08);
    // The underside lies just behind the pivot.
    let (s, c) = heading.to_radians().sin_cos();
    let lift = -WEAVE_MIN[2] * k;
    part(
        WEAVE,
        [x + s * lift, y - c * lift, base + top - WEAVE_MAX[1] * k],
        heading,
        across(k),
    )
}

/// Matte sheets closing both ends of a wall tank from the wall to its front,
/// or None where the case is too shallow for one of full height.
pub(super) fn curtains(d: &reef::Display, base: f32) -> Option<[Extra; 2]> {
    // Clear of the 150 mm wall lining, and behind the end glass.
    const BACK: f32 = 0.151;
    const LOW: f32 = 0.157;
    let high = d.tank.front() + reef::REVEAL - 0.014;
    let k = ((high - LOW) / (WEAVE_MAX[1] - WEAVE_MIN[1]) * 100.).floor() / 100.;
    let half = WEAVE_PLAIN * 0.5 * k;
    let (sill, head) = (furnish::SURFACE + d.tank.base, CEILING);
    if 2. * half < head - sill + 0.10 || BACK + WEAVE_MAX[2] * k > reef::END {
        return None;
    }
    // The plain part covers the glass and ends above the ceiling, so both
    // fringes stay inside the decks.
    let z = head + 0.05 - half;
    Some([-1., 1.].map(|side: f32| {
        // Turned the other way, the off-centre width changes sign.
        let middle = (WEAVE_MIN[1] + WEAVE_MAX[1]) * 0.5 * k * side;
        let [x, y] = d.point(
            side * (d.width * 0.5 - BACK + WEAVE_MIN[2] * k),
            (LOW + high) * 0.5 + middle,
        );
        part(
            WEAVE,
            [x, y, base + z],
            (d.heading + if side > 0. { 0. } else { 180. }).rem_euclid(360.),
            upright(k),
        )
    }))
}

/// The floor of the tank in a styled room, one broad leaf of cream marble for
/// each case. A sand-coloured cloth shows its weave from close up (HomeScout
/// 20261222-125253-703).
pub(in super::super) const BED: &str = super::tread::MODEL;
/// The wall behind the water of a styled room.
pub(super) const WATER: Stone = Stone::Plaster;
/// A strong blue pane, clean and even. It lets through 21 % of the red, 28 % of
/// the green and 42 % of the blue (HomeScout 20261222-044356-746, before the
/// sky). It turns the pale sheet behind it into deep water.
pub(super) const DEEP: &str = "ds_13_bglass03";
pub(super) const DEEP_BOX: [[f32; 3]; 2] = [[-0.0068, -1.1035, -3.5723], [0.0054, 1.1040, 0.0249]];
/// Top of the marble over the bottom of the tank. Its lip is 15 mm higher and
/// ends just under the edge of the stone in front of it.
pub(super) const BED_TOP: f32 = 0.038;
/// The parts of a tank in a styled room end this far from the wall lines,
/// behind the leaves on the walls at both ends. Those of a wall between two
/// rooms are only 0.03 m from its line.
pub(super) const END_CLOTH: f32 = 0.02;

/// Middles of `n` sheets as long as this, in metres across the display. The
/// outer two end behind the walls at the sides, and the rest share a lap.
fn places(d: &reef::Display, n: usize, long: f32) -> Vec<f32> {
    let free = d.width - 2. * END_CLOTH - long;
    let at = |i: usize| {
        if n > 1 {
            free * (i as f32 / (n - 1) as f32 - 0.5)
        } else {
            0.
        }
    };
    (0..n).map(at).collect()
}

/// The marble under the water of a styled room, from the lining of the wall to
/// the stone in front.
pub(super) fn bed(d: &reef::Display, base: f32) -> Vec<Extra> {
    // The outline of the leaf with its lip, which goes in front. The open line
    // near the other edge then runs behind the blue pane.
    const LIP: f32 = 0.0083;
    const LONG: f32 = 2.9587;
    let edge = d.tank.front() + 0.010;
    let n = d.tank.count;
    let broad = sheet::BROAD[0];
    let each = (d.width - 2. * END_CLOTH + (n - 1) as f32 * 0.02) / n as f32;
    let k = (each / LONG).max((edge - 0.150) / (broad + LIP));
    let k = (k * 100.).ceil() / 100.;
    let along_x = d.heading.rem_euclid(180.) == 0.;
    let flip = d.heading.rem_euclid(360.) >= 180.;
    let lay = |(i, u): (usize, f32)| {
        let [x, y] = d.point(u, edge - (broad * 0.5 + LIP) * k);
        let z = base + furnish::SURFACE + d.tank.base + BED_TOP - i as f32 * 0.002;
        sheet::broad(Stone::Pale, [x, y, z], along_x, flip, k)
    };
    places(d, n, LONG * k)
        .into_iter()
        .enumerate()
        .map(lay)
        .collect()
}

/// How far from the wall line the blue pane stands, or None where the water is
/// too shallow for one. Behind it is room for the lamps which light the wall,
/// and the pale lamps in front are too far away to be mirrored in it.
pub(super) fn deep_at(d: &reef::Display) -> Option<f32> {
    (d.tank.count == 1).then(|| d.tank.front() - 0.748 * d.tank.size()[1])
}

/// The blue pane behind the corals of a styled room, lying, from the deck to
/// inside the ceiling at `high` and into the walls at both ends.
pub(super) fn deep(d: &reef::Display, [base, high]: [f32; 2]) -> Option<Extra> {
    let out = deep_at(d)?;
    let [lo, hi] = DEEP_BOX;
    let k = ((d.width - 2. * END_CLOTH) / (hi[2] - lo[2]) * 100.).ceil() / 100.;
    // The ceiling has 0.16 m over its face.
    let up = high + 0.150 - (hi[1] - lo[1]) * k * 0.5;
    let [x, y] = d.point(0., out);
    let turn = [90., 0., bearing(d, [0., 1.])];
    let at = [x, y, base + up];
    Some(sheet::flat(DEEP, sheet::middle(DEEP_BOX), at, turn, k))
}

/// The wall behind the water of a styled room, from below the marble into the
/// ceiling at `high`, in as few sheets as there can be.
pub(super) fn water_back(d: &reef::Display, [base, high]: [f32; 2]) -> Vec<Extra> {
    const LAP: f32 = 0.02;
    let top = high + 0.025;
    // Under the top of the marble.
    let foot = furnish::SURFACE + d.tank.base + 0.03;
    let [tall, long] = WATER.size();
    let wide = d.width - 2. * END_CLOTH;
    // One which has to be larger than its wall comes through the next one or
    // through the floor.
    let fits = |(across, up): (usize, usize)| {
        let [n, m] = [across, up].map(|v| v as f32);
        let k = ((wide + (n - 1.) * LAP) / n / long).max((top - foot + (m - 1.) * LAP) / m / tall);
        let k = (k * 100.).ceil() / 100.;
        (long * k < d.width && tall * k < top + 0.10).then_some((across, up, k))
    };
    let kinds = [(1, 1), (1, 2), (2, 1), (2, 2), (3, 1), (3, 2)];
    let (across, up, k) = kinds.into_iter().find_map(fits).unwrap_or((1, 1, 1.));
    let mut out = Vec::new();
    for row in 0..up {
        // The upper row ends in the ceiling, the lower one starts under the marble.
        let z = if row == 0 {
            top - tall * k * 0.5
        } else {
            foot - 0.08 + tall * k * 0.5
        };
        for u in places(d, across, long * k) {
            // Its back clears the lining of the wall.
            let from = 0.155 + WATER.deep() * k + out.len() as f32 * 0.002;
            let [x, y] = d.point(u, from);
            let look = Look::Side(bearing(d, [0., 1.]));
            out.push(sheet::leaf(WATER, [x, y, base + z], look, true, k));
        }
    }
    out
}

/// A clear pane in a dark frame, 5.5 x 2.2 m, the front of the tank in a styled
/// room. Its glass had no dirt before a dark wood (scout picture). The bars of
/// the frame are about 0.1 m wide.
pub(in super::super) const FRONT: &str = "glass_frag_dn02b_clb_1_5m4_2m1";
pub(super) const FRONT_BOX: [[f32; 3]; 2] = [[-2.7278, -0.0693, 0.], [2.7275, 0.0693, 2.2031]];
/// How high the lower bar of the frame is at the most, measured at 0.097 m in a
/// picture. Moss is painted on it (HomeScout 20261222-151122-667).
const BAR: f32 = 0.100;
/// The lower bar ends this far over the bottom of the tank, 4 mm under the edge
/// of the stone in front.
const BAR_TOP: f32 = 0.051;

/// How far the leaves on the walls at both ends of a tank stand from the wall
/// lines, the end at the low side of the display first.
pub(super) fn ends(plan: &Plan, d: &reef::Display) -> [f32; 2] {
    let house = plan.house;
    [-0.5, 0.5].map(|side| {
        let at = d.point(side * d.width, 1.);
        let edge = |i: usize| {
            [house.min[i], house.max[i]]
                .iter()
                .any(|v| (v - at[i]).abs() < 0.01)
        };
        if edge(0) || edge(1) { 0.140 } else { 0.030 }
    })
}

/// The framed pane, and the stone of the walls from there to the ceiling at
/// `ceiling` where the pane is lower than the opening. A club has dark wood there, because its
/// grey stone would need one leaf more.
///
/// The frame has one broad post and a thin one. So a single pane gets a second
/// one turned round, and the last pane in a row is turned as well. Both broad
/// posts stand just before the leaves on the walls, which are `ends` thick.
pub(super) fn front(
    d: &reef::Display,
    [base, ceiling]: [f32; 2],
    stone: Stone,
    ends: [f32; 2],
) -> Vec<Extra> {
    /// Of a post in the leaf beside it.
    const IN: f32 = 0.004;
    let [lo, hi] = FRONT_BOX;
    let [long, deep, high] = std::array::from_fn(|i| hi[i] - lo[i]);
    let foot = |k: f32| furnish::SURFACE + d.tank.base + BAR_TOP - BAR * k;
    let wide = d.width - 2. * END_CLOTH;
    // As few panes as there can be. The upper bar of one may stay in the
    // ceiling, which has 0.16 m over its face.
    let open = d.width - ends[0] - ends[1] + 2. * IN;
    let scale = |n: usize| (open / n as f32 / long * 1000.).ceil() / 1000.;
    let n = (1..).find(|&n| foot(scale(n)) + high * scale(n) < ceiling + 0.13);
    let n = n.unwrap_or(1);
    let mut k = scale(n);
    let mut gap = ceiling - foot(k) - high * k;
    if gap < 0.045 {
        // A gap this small closes with a slightly larger pane. Its ends then go
        // 0.05 m deeper into the walls at the most.
        k = ((k + gap.max(0.) / (high - BAR)) * 1000.).ceil() / 1000.;
        gap = 0.;
    }
    let foot = foot(k);
    let open = open.max(long * k * n as f32);
    let out = d.tank.front() + 0.008 - deep * k * 0.5;
    let turn = [0., 0., bearing(d, [1., 0.])];
    let inner = [(lo[0] + hi[0]) * 0.5, 0., 0.];
    // `n` pieces of the length `long` side by side, over `wide` metres.
    let row = |n: usize, long: f32, wide: f32| {
        let at = move |i: usize| (wide - long) * (i as f32 / (n - 1).max(1) as f32 - 0.5);
        (0..n).map(move |i| if n > 1 { at(i) } else { 0. })
    };
    let middle = (ends[0] - ends[1]) * 0.5;
    let count = n.max(2);
    let pane = |(i, u): (usize, f32)| {
        // Two in one place stand 2 mm apart, so that the bars do not flicker.
        let back = if n == 1 { i as f32 * 0.002 } else { 0. };
        let [x, y] = d.point(middle + u, out - back);
        let round = if i + 1 == count { 180. } else { 0. };
        let turn = [0., 0., turn[2] + round];
        sheet::flat(FRONT, inner, [x, y, base + foot], turn, k)
    };
    let panes = row(count, long * k, open).enumerate();
    let mut all: Vec<Extra> = panes.map(pane).collect();
    if gap > 0. {
        // The fewest leaves which reach from the ceiling to behind the upper
        // bar, at most 0.15 m below it, and end inside the walls.
        let of = match stone {
            Stone::Pale => [Stone::SlimPale, Stone::Pale84],
            _ => [Stone::SlimWalnut, Stone::Walnut],
        };
        let kinds = (1..=6).flat_map(|n| of.map(|s| (n, s)));
        let mut fits = kinds.filter_map(|(n, stone)| {
            let [broad, long] = stone.size();
            let each = (wide + (n - 1) as f32 * 0.02) / n as f32;
            let k = ((gap + 0.075) / broad).max(each / long);
            let k = (k * 100.).ceil() / 100.;
            let fits = broad * k <= gap + 0.295 && long * k <= wide + 0.09;
            fits.then_some((n, stone, broad * k, long * k, k))
        });
        if let Some((n, stone, broad, long, k)) = fits.next() {
            let look = Look::Side(bearing(d, [0., 1.]));
            all.extend(row(n, long, wide).enumerate().map(|(i, u)| {
                let [x, y] = d.point(u, out - i as f32 * 0.004);
                let up = ceiling + 0.045 - broad * 0.5;
                sheet::leaf(stone, [x, y, base + up], look, true, k)
            }));
        }
    }
    all
}

/// Whether a leaf can be seen by someone who looks along `way`. The back of
/// some stone is not drawn.
pub(super) fn drawn(p: &Extra, way: [f32; 3]) -> bool {
    let p = super::explicit(p);
    let stone = Stone::ALL.into_iter().find(|s| mm3(s.model()) == p.model);
    let normal = match stone {
        Some(s) if s.two_sided() => return true,
        Some(s) => s.normal(),
        // Nobody has seen this stone from behind.
        None if p.model == mm3(super::finish::MODEL) => [1., 0., 0.],
        None => return true,
    };
    let front = super::site::turned(normal, &p);
    front.iter().zip(way).map(|(a, b)| a * b).sum::<f32>() < 0.
}

/// Whether leaves of the house cover the wall at one end of a tank, from the
/// cloth behind the water to its front. -1 is the end at the low side of the
/// display.
fn lined(d: &reef::Display, [base, high]: [f32; 2], side: f32, house: &[Extra]) -> bool {
    const STEP: f32 = 0.25;
    let half = d.width * 0.5;
    let (foot, front) = (furnish::SURFACE + d.tank.base, d.tank.front() - STEP);
    let [far, near] = [0.35, front].map(|v| [0.30, -0.05].map(|by| d.point(side * (half - by), v)));
    let thin = usize::from((far[0][0] - far[1][0]).abs() < 0.01);
    let [a, b] = [far[0][thin], far[1][thin]];
    let (low, up) = (a.min(b), a.max(b));
    // Leaves which stand along this wall, seen from the water.
    let mut way = [0.; 3];
    way[thin] = (d.point(side, 0.)[thin] - d.point(0., 0.)[thin]).signum();
    let seen = house
        .iter()
        .filter(|p| p.role == Role::Finish && drawn(p, way));
    let boxes = seen.filter_map(super::facade::bounds).filter(|b| !b.0);
    let leaves: Vec<_> = boxes
        .map(|b| b.1)
        .filter(|[p, q]| q[thin] - p[thin] < 0.3 && p[thin] < up && low < q[thin])
        .collect();
    let grid = |from: f32, to: f32| {
        let n = ((to - from) / STEP).ceil().max(1.);
        (0..=n as i32).map(move |i| from + (to - from) * i as f32 / n)
    };
    grid(far[0][1 - thin], near[0][1 - thin]).all(|v| {
        grid(foot + 0.05, high - 0.08).all(|z| {
            let covers = |[p, q]: &[[f32; 3]; 2]| {
                p[1 - thin] < v && v < q[1 - thin] && p[2] < base + z && base + z < q[2]
            };
            leaves.iter().any(covers)
        })
    })
}

/// The same sheet at the ends of the tank in a styled room where the wall is
/// bare, upright, from the lining of the wall to behind the stone front.
/// `house` has every piece which is there already.
pub(super) fn water_ends(d: &reef::Display, floor: [f32; 2], house: &[Extra]) -> Vec<Extra> {
    const LOW: f32 = 0.157;
    // Inside the ceiling. The foot stays in the deck.
    let top = floor[1] + 0.05;
    let front = d.tank.front() + reef::REVEAL - 0.014;
    let [wide, long] = WATER.size();
    let need = (top - furnish::SURFACE - d.tank.base + 0.05) / long;
    let scale = |n: usize| {
        let each = (front - LOW + (n - 1) as f32 * 0.02) / n as f32;
        ((each / wide).max(need) * 100.).ceil() / 100.
    };
    let n = 1 + usize::from(long * scale(1) > top + 0.10);
    let k = scale(n);
    let half = wide * k * 0.5;
    let up = floor[0] + top - long * k * 0.5;
    let mut out = Vec::new();
    for side in [-1., 1.] {
        if lined(d, floor, side, house) {
            continue;
        }
        for (i, at) in [front - half, LOW + half].into_iter().take(n).enumerate() {
            // Its back clears the lining of the wall.
            let u = d.width * 0.5 - 0.152 - WATER.deep() * k - i as f32 * 0.002;
            let [x, y] = d.point(side * u, at);
            let look = Look::Side(bearing(d, [-side, 0.]));
            out.push(sheet::leaf(WATER, [x, y, up], look, false, k));
        }
    }
    out
}

/// The stone of the walls on both ends of a tank which stands free of them, as
/// somebody beside the tank sees it: from the wall to the front and from the
/// deck to the ceiling at `high`. The sheets of `water_ends` look into the
/// water, and their backs are not drawn.
pub(super) fn free_ends(d: &reef::Display, [base, high]: [f32; 2], stone: Stone) -> Vec<Extra> {
    /// Past the pane, whose ends go up to 0.024 m further than the display.
    const CLEAR: f32 = 0.03;
    let mut out = Vec::new();
    for side in [-1., 1.] {
        let wall = d.point(side * d.width * 0.5, 0.);
        let front = d.point(side * d.width * 0.5, d.tank.front() + reef::REVEAL);
        let along = usize::from((wall[0] - front[0]).abs() < 0.01);
        // The front may show the edge of a leaf. The wall may not have it.
        let up = front[along] > wall[along];
        let past = if up { [0., 0.03] } else { [0.03, 0.] };
        let field = Field {
            along: [wall[along].min(front[along]), wall[along].max(front[along])],
            // Into the deck and the ceiling.
            up: [-0.02, high + 0.02],
            past: [past[0], past[1], 0.08, 0.08],
        };
        let yaw = bearing(d, [side, 0.]);
        for t in sheet::leaves(field, stone).unwrap_or_default() {
            let behind = t.layer_on(yaw) as f32 * 0.005;
            let u = d.width * 0.5 + CLEAR + 0.01 + stone.deep() * t.k - behind;
            let mut at = d.point(side * u, 0.);
            at[along] = t.along;
            let look = Look::Side(yaw);
            let at = [at[0], at[1], base + t.up];
            out.push(sheet::leaf(stone, at, look, t.upright, t.k));
        }
    }
    out
}

/// A direction across the display and out from its wall, in degrees.
fn bearing(d: &reef::Display, [u, v]: [f32; 2]) -> f32 {
    let (a, b) = (d.point(0., 0.), d.point(u, v));
    (b[1] - a[1]).atan2(b[0] - a[0]).to_degrees()
}

pub(super) fn part(name: &str, at: [f32; 3], heading: f32, tilt: f32) -> Extra {
    Extra {
        model: mm3(name),
        at: world(at),
        heading,
        tilt,
        nosnap: true,
        ..Extra::PLAIN
    }
}

// Loaded bounds of the marble slab.
const SLAB_X: [f32; 2] = [-0.49707, 0.49756396];
const SLAB_Y: [f32; 2] = [-0.05806032, 0.0070177773];
const SLAB_Z: f32 = 0.276367;

/// One straight row of slabs along a street edge, laid flat. `front` is the
/// visible face and `top` the upper surface.
pub(super) fn ledge([lo, hi]: [f32; 2], front: f32, top: f32, scale: f32) -> Vec<Extra> {
    let width = (SLAB_X[1] - SLAB_X[0]) * scale;
    let count = ((hi - lo) / width).ceil().max(2.) as usize;
    let step = (hi - lo - width) / (count - 1) as f32;
    (0..count)
        .map(|i| {
            // 3 mm keeps the laps from flickering.
            let stagger = (i % 2) as f32 * 0.003;
            part(
                jamb::MODEL,
                [
                    lo - SLAB_X[0] * scale + i as f32 * step,
                    front + stagger + SLAB_Z * scale,
                    top - stagger + SLAB_Y[0] * scale,
                ],
                0.,
                flat(scale),
            )
        })
        .collect()
}

/// One entrance step centred on `x`, with its nose at `front` and its walking
/// surface at `top`.
pub(super) fn step(x: f32, front: f32, top: f32, scale: f32) -> Extra {
    part(
        jamb::MODEL,
        [
            x - (SLAB_X[0] + SLAB_X[1]) * 0.5 * scale,
            front + SLAB_Z * scale,
            top + SLAB_Y[0] * scale,
        ],
        0.,
        STEP + (scale * 100.).round(),
    )
}

/// Tapestry and lamps for the measured dining room. All or none.
fn group() -> Vec<Extra> {
    let upper = WALL_HEIGHT + CEILING;
    // Clear of the stone lining, 0.15 m in from the wall line. The upper
    // edge covers both open joints at the head of the wall.
    let mut out = vec![part(
        TAPESTRY,
        [13.842, 15., WALL_HEIGHT + 1.99],
        0.,
        upright(1.),
    )];
    // One over each half of the 3 m table.
    for x in [9.45, 10.85] {
        out.push(part(
            PENDANT,
            [x, 15., upper],
            0.,
            HANGING + (PENDANT_SCALE * 100.).round(),
        ));
    }
    out
}

pub(super) const COUNT: usize = 3;

pub(super) fn dress(s: &mut Shell, plans: &[Plan]) {
    let [ground, upper] = plans else { return };
    // Only where the garden rooms, the front door and the glass on both
    // sides are the measured ones.
    let door = ground.doors.iter().any(|d| {
        matches!(d.entrance, super::super::mansionplan::Entrance::Front(_))
            && d.span.center() == [0., 0.]
    });
    if !door
        || s.pair.is_some()
        || s.stair.is_some()
        || style::garden_seats(upper).is_none()
        || !s
            .street
            .as_ref()
            .is_some_and(super::luxe::Street::has_garden)
        || !s.terms.takes(Want::Tapestry)
        || s.pieces.len() + COUNT > s.terms.most
    {
        return;
    }
    let new = group();
    if new
        .iter()
        .any(|p| s.pieces.iter().any(|q| q.model == p.model && q.at == p.at))
    {
        return;
    }
    s.pieces.extend(new);
    s.finishes += COUNT;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_keep_the_pose_and_the_scale_apart() {
        for k in [0.5, 1., 1.88, 2.88, 5.05, 6.5] {
            for (tag, angles) in [
                (across(k), [90., 0., 30.]),
                (upright(k), [0., -90., 30.]),
                (flat(k), [-90., 0., 30.]),
                (plain(k), [0., 0., 30.]),
                (STEP + (k * 100.).round(), [-90., 0., 30.]),
            ] {
                let (a, scale) = pose(tag, 30.).unwrap();
                assert_eq!(a, angles);
                assert!((scale - k).abs() < 0.0001);
                assert_eq!(is_step(tag), (STEP..PLAIN).contains(&tag));
                assert!(style::pose(tag, 30.).is_none());
                assert!(jamb::Face::from_tilt(tag).is_none());
            }
        }
        for tilt in [0., 90., -90., 180., 270., 360., 1025., 9360., 100_100.] {
            assert!(pose(tilt, 0.).is_none(), "{tilt}");
        }
    }

    #[test]
    fn pendants_hang_between_75_and_90_cm_over_the_table() {
        let top = furnish::SURFACE + 0.75;
        let bottom = CEILING - PENDANT_HEIGHT * PENDANT_SCALE;
        assert!((0.75..0.90).contains(&(bottom - top)), "{}", bottom - top);
        let shade = 0.55936 * PENDANT_SCALE;
        assert!((0.50..0.667).contains(&shade));
    }

    #[test]
    fn the_measured_pair_gets_the_whole_group_and_other_houses_none() {
        use super::super::super::mansionplan::{
            Design, Rect, RoomDoor, RoomKind,
            edit::{Edge, Layout},
        };
        use super::super::sheet::{self, Stone};
        use super::super::{ORIGIN, facade};
        let d = Design::default();
        let mut l = Layout::blank(28, 18, d.garage);
        let ground = l.plan().unwrap();
        l.upstairs = true;
        let source = Layout::from_design(&d).unwrap();
        for (i, (x, kind, edge)) in [
            (-14., RoomKind::Aquarium, Edge::Right),
            (6., RoomKind::Dining, Edge::Left),
        ]
        .into_iter()
        .enumerate()
        {
            let mut p = source.rooms[i];
            p.room.floor = Rect::between([x, 12.], [x + 8., 18.]);
            p.room.spec.kind = kind;
            p.room.spec.door = RoomDoor::Double;
            p.door_edge = edge;
            p.offset_m = 0.;
            l.rooms.push(p);
        }
        let mut plans = [ground, l.plan().unwrap()];
        let mut s = super::super::finished_stack(&plans, false).unwrap();
        // The blinds come after everything else.
        s.pieces.retain(|p| p.model != mm3(sheet::BLIND));
        let at = |p: &Extra| -> [f32; 3] { std::array::from_fn(|i| p.at[i] - ORIGIN[i]) };
        let new = s.pieces[s.pieces.len() - COUNT..].to_vec();
        assert_eq!(new, group());
        let stones: Vec<_> = s
            .pieces
            .iter()
            .filter(|p| {
                let mut stones = Stone::ALL.into_iter();
                stones.any(|n| p.model == mm3(n.model()))
            })
            .map(|p| facade::bounds(p).unwrap().1)
            .collect();
        // The tapestry hangs in front of every leaf on that wall, up to the
        // ceiling.
        let [x, _, z] = at(&new[0]);
        let lining: Vec<_> = stones
            .iter()
            .filter(|[a, b]| a[0] > 13.5 && b[0] < 14. && a[2] > 3.4 && b[2] - a[2] > 2.)
            .collect();
        assert!(!lining.is_empty());
        assert!(lining.iter().all(|[a, _]| x < a[0] - 0.005));
        assert!((7.47..7.505).contains(&(z + 1.5)));
        // Each pendant hangs over a warm lamp above the table.
        for p in &new[1..3] {
            let [x, y, _] = at(p);
            let lamp = world([x, y, WALL_HEIGHT + 1.55]);
            assert!(super::super::lights::layout(&plans).iter().any(|l| {
                let q = l.position();
                (0..3).all(|i| (q[i] - lamp[i]).abs() < 0.001)
            }));
        }
        // A second pass, or another room, leaves the house alone.
        let before = (s.pieces.len(), s.finishes);
        dress(&mut s, &plans);
        assert_eq!((s.pieces.len(), s.finishes), before);
        plans[1].rooms[0].spec.kind = RoomKind::Bedroom;
        s.pieces.truncate(before.0 - COUNT);
        dress(&mut s, &plans);
        assert_eq!(s.pieces.len(), before.0 - COUNT);
    }
}
