//! The house of a drawing as an architect's model on the desk. Every piece of
//! the house stands here at the scale of the board, so the model can only show
//! what the builder will build. The table and its base do not change.
use super::super::mansionplan::Rect;
use super::super::mansiontrial::{Kind, Lamp, Part, Seen, Shown, stand};
use super::proven::proven;
use super::*;

pub(super) const TANK: &str = "prop_am_terrarium_reptile_02a";
pub(super) const SAND: &str = "mint_rug_20a";
/// Scale of a tank's case over that of the cloth which is its sand: 0.654 m
/// and 3.09 m wide at natural size.
pub(super) const CASE_OF_SAND: f32 = 4.72;
/// The stones of the base and the walls.
pub(super) const PALE: &str = "prop_am_bk04_marble_05a_1m517x3";
pub(super) const GREY: &str = "prop_am_bk04_stonepanel_05a_1_517x3m";
const MARKER: &str = "prop_am_cat_toy_01a";
pub(super) const DRAW_EYE: Point = [0.39, -0.01, 2.67];
const ROOM_INSET: f32 = 0.025;
/// Four pins go on top of every model.
pub(super) const MODEL_BUDGET: usize = LIMIT - 4;
/// The ground under the model leaves a border of the table all round. It is
/// never narrower than this either.
const GROUND: [f32; 2] = [1.3, 2.2];
const GROUND_DEEP: f32 = 1.286;
/// The ground goes on this far beside the plot, in metres of the house. The
/// last of them on the garden side are water.
const AROUND: f32 = 3.;
const SHORE: f32 = 2.;
/// The table transform reserves 12 cm per side of this.
const SIZE: [f32; 2] = [2.26, 1.44];
/// Largest scale of the model, for a house as small as the desk allows.
const MOST: f32 = 0.0422;
/// The floors lie this much over the base, or the two would flicker.
const LIFT: f32 = 0.001;
/// The walls of a storey reach this high, in metres.
const WALL_TOP: f32 = 3.52;

/// Two stone bowls over each other with a baluster in the upper one, and
/// running water.
const FOUNTAIN: &str = "prop_am_garden_fountain_01a";
/// A stone bowl on a foot, 0.446 m wide, without water.
const BOWL: &str = "prop_am_birdbath_01a";
const BALUSTER: &str = "prefab_am_balustrade_c_single_01";
/// What stands for the fountain: model, its height in metres, its scale, and
/// how far its top is over the ground, from the pictures of the object scout.
/// The lower ends are in the ground and in the bowl below.
const STILL: [(&str, f32, f32, f32); 3] = [
    (BOWL, 0.698, 1.39 / 0.446, 0.62),
    (BOWL, 0.698, 0.96 / 0.446, 0.95),
    (BALUSTER, 0.779, 0.75, 1.40),
];

// Use the same fitted drawing plane for the cursor, the building and its
// doors. The entrance walk needs 315 mm even on a shallow custom site.
fn board(plan: &Plan) -> Option<Table<'_>> {
    let max_unit = MOST.min(0.918 / (plan.bounds.max[1] - plan.house.min[1]));
    let width = ((plan.bounds.max[0] - plan.bounds.min[0]) * max_unit + 0.24).min(SIZE[0]);
    let size = [width, SIZE[1]];
    let table = Table::fit(plan, [0.; 3], 0., size)?;
    let front = table.world([0., plan.house.min[1], 0.])[1];
    if front < -0.318 {
        Table::fit(plan, [0., -0.318 - front, 0.], 0., size)
    } else {
        Some(table)
    }
}

/// Eye, aim and lens of a camera, in desk coordinates for `Site::point`.
pub(super) type Pose = (Point, Point, f32);

/// The upper model has no driveway or garage. Keep the house on the
/// drawing plane, but compose the camera around the visible storey.
pub(super) fn upper_view(plan: &Plan) -> Option<Pose> {
    framed(&board(plan)?, plan.house, HEIGHT, 1.75, [0.8, 0.6], 1.)
}

/// The terrace on the garden side from close by, low enough to look in under
/// its roof. It takes in the longest row of sunbeds, whatever stands there, so
/// the camera rests while the player compares.
pub(super) fn garden_view(plan: &Plan) -> Option<Pose> {
    /// Half of 4 sunbeds, and the wall behind them, in metres.
    const ROW: f32 = 5.8;
    const WALL: f32 = 0.5;
    let table = board(plan)?;
    let (house, middle) = (plan.house, plan.house.center()[0]);
    let r = Rect::between(
        [house.min[0].max(middle - ROW), house.max[1] - WALL],
        [house.max[0].min(middle + ROW), plan.bounds.max[1] + 1.],
    );
    framed(
        &table,
        r,
        WALL_TOP * unit(&table),
        0.95,
        [0.42, 0.9075],
        -1.,
    )
}

/// The house from the street, `high` as it stands on the table, over the
/// front wall and onto the walls of its rooms. None for one which is too large
/// to be seen from so near. Further away the player would stand in the picture.
pub(super) fn street_view(plan: &Plan, high: f32) -> Option<Pose> {
    let table = board(plan)?;
    let views = [
        (1.3, [0.67, 0.7424]),
        (1.55, [0.67, 0.7424]),
        (1.75, [0.8, 0.6]),
    ];
    let views = views.map(|(d, slope)| framed(&table, plan.house, high, d, slope, 1.));
    let views = views.into_iter().flatten();
    views.reduce(|a, b| if a.2 <= 60. { a } else { b })
}

/// How high the walls of a storey are on the table, and how high `floors` of
/// them with their roof are.
pub(super) fn heights(plan: &Plan, floors: usize) -> Option<[f32; 2]> {
    let unit = unit(&board(plan)?);
    Some([WALL_TOP, floors as f32 * WALL_HEIGHT].map(|h| h * unit))
}

/// Where a camera at `eye` sees a lamp in the polished table.
pub(super) fn mirrored(eye: Point, lamp: Point) -> [f32; 2] {
    let [a, b] = [eye, lamp].map(|p| p[2] - TOP);
    [0, 1].map(|i| eye[i] + (lamp[i] - eye[i]) * a / (a + b))
}

/// The ground covers this much of the table around the mirrored lamps, which
/// are blurred spots. Behind `EDGE` the table ends.
const SPOT: f32 = 0.08;
const EDGE: f32 = 0.62;

/// Every camera on the model of a house, open or with all `floors`.
pub(super) fn eyes(plan: &Plan, floors: usize) -> Vec<Point> {
    let mut poses: Vec<_> = PRESETS.map(Some).into();
    poses.extend([upper_view(plan), garden_view(plan)]);
    let high = heights(plan, floors).into_iter().flatten();
    poses.extend(high.map(|h| street_view(plan, h)));
    poses.extend((0..plan.rooms.len()).map(|i| room_view(plan, i)));
    poses.into_iter().flatten().map(|p| p.0).collect()
}

/// Every place where a lamp over the desk is mirrored in the table while the
/// player looks at that model.
fn spots(plan: &Plan, floors: usize) -> Vec<[f32; 2]> {
    let site = Site {
        floor: [0.; 3],
        yaw: 0.,
    };
    let lamps = [1, floors].map(|n| canopy(site, plan, n));
    let lamps: Vec<_> = lamps.iter().flatten().flat_map(|c| c.at).collect();
    let eyes = eyes(plan, floors);
    let all = eyes
        .iter()
        .flat_map(|&e| lamps.iter().map(move |&l| mirrored(e, l)));
    all.filter(|[_, y]| y.abs() < EDGE + SPOT).collect()
}

/// The house with its garage.
fn drawn(plan: &Plan) -> Rect {
    if plan.garage.bays.is_empty() {
        return plan.house;
    }
    plan.house.union(plan.garage.floor)
}

/// The same on the table.
pub(super) fn footprint(plan: &Plan) -> Option<Rect> {
    let table = board(plan)?;
    let r = drawn(plan);
    let [a, b] = [r.min, r.max].map(|[x, y]| table.world([x, y, 0.]));
    Some(Rect::between([a[0], a[1]], [b[0], b[1]]))
}

/// A box on the table, `high` from the ground, from `d` away. `slope` is how
/// far down and how far across that is. `side` is 1 from the street and -1
/// from the garden.
fn framed(
    table: &Table,
    r: Rect,
    high: f32,
    d: f32,
    [down, over]: [f32; 2],
    side: f32,
) -> Option<Pose> {
    let [x, y] = r.center();
    let [mx, my, _] = table.world([x, y, 0.]);
    let [ex, ey, _] = table.world([r.max[0], r.max[1], 0.]);
    if ![mx, my, ex, ey].into_iter().all(f32::is_finite) || ex <= mx || ey <= my {
        return None;
    }
    // Fit all eight corners. Shift the optical axis toward the HUD,
    // preserving a gutter even on a 4:3 display.
    let mut tangent = 0.31_f32;
    let hx = ex - mx + 0.034;
    let hy = ey - my + 0.034;
    let hz = high * 0.5 + 0.0125;
    for x in [-hx, hx] {
        for y in [-hy, hy] {
            let right = x * 0.96 + y * 0.28;
            let along = y * 0.96 - x * 0.28;
            for z in [-hz, hz] {
                let depth = d + over * along - down * z;
                let up = down * along + over * z;
                tangent = tangent
                    .max(up.abs() / (0.88 * depth))
                    .max(right / (depth * 0.32 * 4. / 3. + 0.38 * d))
                    .max(-right / (depth * 0.92 * 4. / 3. - 0.38 * d));
            }
        }
    }
    let lens = 2. * tangent.atan().to_degrees();
    if !(10.0..=70.0).contains(&lens) {
        return None;
    }
    let shift = side * 0.38 * d * tangent;
    let aim = [mx + 0.96 * shift, my + 0.28 * shift, BASE + high * 0.5];
    let across = side * over * d;
    let eye = [
        aim[0] + 0.28 * across,
        aim[1] - 0.96 * across,
        aim[2] + down * d,
    ];
    Some((eye, aim, lens))
}

/// Frame the selected room on the same board as the model, even when the
/// garage is hidden upstairs. Return desk coordinates for Site::point.
pub(super) fn room_view(plan: &Plan, index: usize) -> Option<Pose> {
    let room = plan.rooms.get(index)?.floor;
    let table = board(plan)?;
    let [x0, y0, _] = table.world([room.min[0], room.min[1], 0.]);
    let [x1, y1, _] = table.world([room.max[0], room.max[1], 0.]);
    if ![x0, y0, x1, y1].into_iter().all(f32::is_finite) || x1 <= x0 || y1 <= y0 {
        return None;
    }

    // Look from the entrance toward the feature wall. Rotate the control
    // gutter with the camera, never with the sheet or the table.
    let (axis, sign) = plan.rooms[index].inward(plan)?;
    let size = [x1 - x0, y1 - y0];
    let width = size[1 - axis] + 2. * ROOM_INSET;
    let depth = size[axis] + 2. * ROOM_INSET;
    // Give the tall screen and chair backs depth in larger rooms.
    // Keep a shallower angle when the near wall would hide the floor.
    let angle = (size[axis] * 0.18 / HEIGHT).atan().min(20_f32.to_radians());
    let (s, c) = angle.sin_cos();
    let distance = 1.45;
    let near = distance - (depth * s + HEIGHT * c) * 0.5;
    if near <= 0. {
        return None;
    }
    // Reserve the right-hand controls and a border on a 4:3 client. Cap
    // magnification in tiny rooms and fall back to overhead for huge ones.
    let span = (width / 0.78)
        .max((depth * c + HEIGHT * s) / 0.80)
        .max(0.34);
    let fov = 2. * (span * 0.5 / near).atan().to_degrees();
    if !(10.0..=70.0).contains(&fov) {
        return None;
    }
    let mut aim = [(x0 + x1) * 0.5, (y0 + y1) * 0.5, BASE + HEIGHT * 0.5];
    let right = if axis == 1 { sign } else { -sign };
    aim[1 - axis] += right * 0.19 * span;
    let mut eye = aim;
    eye[axis] -= sign * distance * s;
    eye[2] += distance * c;
    Some((eye, aim, fov))
}

/// One red striped ball per point. The measured pivot is at the centre of
/// the 45.9 mm ball. Coincident corners stack until the cursor moves away.
pub(super) fn markers(site: Site, plan: &Plan, corners: &[[f32; 2]]) -> Vec<Piece> {
    let Some(table) = board(plan) else {
        return Vec::new();
    };
    let wall = WALL_TOP * unit(&table);
    corners
        .iter()
        .enumerate()
        .map(|(i, &p)| {
            let mut at = table.world([p[0], p[1], 0.]);
            let level = corners[..i].iter().filter(|&&q| q == p).count();
            at[2] = BASE + wall + 0.027 + level as f32 * 0.046;
            // Raised pins would appear farther from the camera axis than
            // the wall tops. Follow the overhead sight line in desk space.
            let ratio = (DRAW_EYE[2] - at[2]) / (DRAW_EYE[2] - BASE - wall);
            for axis in 0..2 {
                at[axis] = DRAW_EYE[axis] + (at[axis] - DRAW_EYE[axis]) * ratio;
            }
            Piece {
                model: mm3(MARKER),
                at: site.point(at),
                heading: site.yaw,
                tilt: 0.,
                pitch: 0.,
                scale: 1.,
            }
        })
        .collect()
}

pub(super) fn fits(plan: &Plan) -> bool {
    board(plan).is_some()
}

fn unit(table: &Table) -> f32 {
    table.world([0., 0., 1.])[2]
}

/// A lamp of the house at its place in the model.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Glow {
    pub at: Point,
    pub color: [u64; 3],
    pub range: f32,
    /// True to scale: as much light on a wall as in the house.
    pub power: f32,
}

/// Four equal lamps over the desk. They hang around the drawn house and outside
/// its walls, so the walls get light as well as the roof.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub(super) struct Canopy {
    pub at: [Point; 4],
    pub range: f32,
    /// Power of each, as a share of the one which the desk asks for.
    pub share: f32,
}

/// `floors` is how many of them the model shows.
pub(super) fn canopy(site: Site, plan: &Plan, floors: usize) -> Option<Canopy> {
    /// From the walls of the house, and over its roof.
    const BESIDE: f32 = 0.30;
    const OVER: f32 = 0.79;
    /// The middle of every roof gets the light of one lamp of full power this
    /// far over it, near or far as the four may hang.
    const AS_ONE: f32 = 0.86;
    let table = board(plan)?;
    let r = footprint(plan)?;
    let [x, y] = r.center();
    let dx = ((r.max[0] - r.min[0]) * 0.4).max(BESIDE);
    let dy = ((r.max[1] - r.min[1]) * 0.5 + BESIDE).max(2. * BESIDE);
    let z = BASE + floors as f32 * WALL_HEIGHT * unit(&table) + OVER;
    let away = dx * dx + dy * dy + OVER * OVER;
    Some(Canopy {
        at: [[-1., -1.], [1., -1.], [-1., 1.], [1., 1.]]
            .map(|[i, j]| site.point([x + i * dx, y + j * dy, z])),
        range: 2.3,
        share: away * away.sqrt() / (4. * OVER * AS_ONE * AS_ONE),
    })
}

/// The model of one floor without anything over it, and the whole house.
#[derive(Clone, Default, PartialEq, Debug)]
pub(super) struct Views {
    pub open: Vec<Piece>,
    pub whole: Vec<Piece>,
    /// Over the open floor and over the whole house.
    pub canopy: [Canopy; 2],
    /// The lamps of the open floor and of the whole house.
    pub lamps: [Vec<Glow>; 2],
    /// Pieces of the house which found no place among the ones of the table.
    pub left_out: [usize; 2],
    /// Pieces whose models nobody has seen at the size of a table yet.
    pub unproven: [usize; 2],
    /// How many floors of a high house `whole` shows, if not all.
    pub floors: Option<usize>,
}

/// The table, what always lies on it and the ground around a house of so many
/// floors, which may be a `dark` one.
pub(super) fn table(site: Site, plan: &Plan, floors: usize, dark: bool) -> Vec<Piece> {
    let put = |name: &str, [x, y, z]: Point, turn: f32| Piece {
        model: mm3(name),
        at: site.point([x, y, z]),
        heading: site.yaw + turn,
        tilt: 0.,
        pitch: 0.,
        scale: 1.,
    };
    let z = TOP + 0.002;
    let mut out = vec![
        put(DESK, [0.; 3], 0.),
        put("prop_am_book_architecture_stack_01a", [-1.45, 0.2, z], -10.),
        put("prop_am_books_nautical_01a", [-1.44, -0.2, z], 8.),
        put("veg_pot_bonsai_int_01", [1.46, 0.22, z], 18.),
    ];
    if let Some((area, shore)) = plot(plan, floors) {
        let [x, y] = area.center();
        let ground = stand([0, 1].map(|i| area.max[i] - area.min[i]), shore, dark);
        out.extend(ground.iter().map(|p| placed(site, p, [x, y, BASE], 1.)));
    }
    out
}

/// The ground around a house on the table, and how much of it is water. It
/// also hides every place where the table would mirror a lamp.
pub(super) fn plot(plan: &Plan, floors: usize) -> Option<(Rect, f32)> {
    let table = board(plan)?;
    let [mut low, mut high] = [(plan.bounds.min, -AROUND), (plan.bounds.max, AROUND)]
        .map(|(p, by)| table.world([p[0] + by, 0., 0.])[0]);
    for [x, _] in spots(plan, floors) {
        (low, high) = (low.min(x - SPOT), high.max(x + SPOT));
    }
    let [least, most] = GROUND.map(|v| v * 0.5);
    let y = GROUND_DEEP * 0.5;
    let area = Rect::between([low.clamp(-most, -least), -y], [high.clamp(least, most), y]);
    let garden = table.world([0., plan.bounds.max[1], 0.])[1];
    let shore = (area.max[1] - garden).min(SHORE * unit(&table));
    Some((area, shore))
}

/// A piece in metres about its own origin, on the table at `at`.
fn placed(site: Site, p: &super::super::Extra, at: Point, unit: f32) -> Piece {
    Piece {
        model: p.model,
        at: site.point(std::array::from_fn(|i| at[i] + p.at[i] * unit)),
        heading: (site.yaw + p.heading).rem_euclid(360.),
        tilt: p.tilt,
        pitch: p.pitch,
        scale: p.scale * unit,
    }
}

/// The water, smoke or fire of a model has no scale. It is as large on the
/// table as at the house, so a still likeness stands here.
fn still(part: &Part) -> impl Iterator<Item = Part> + use<> {
    let part = *part;
    let runs = part.prop.model == mm3(FOUNTAIN);
    let likeness = STILL.into_iter().filter(move |_| runs);
    let likeness = likeness.map(move |(name, high, k, top)| {
        let mut p = part;
        (p.prop.model, p.prop.scale) = (mm3(name), k);
        p.prop.at[2] += top - high * k;
        p
    });
    (!runs).then_some(part).into_iter().chain(likeness)
}

/// `plan` is the floor on the board. All floors share one drawing plane.
pub(super) fn views(site: Site, plan: &Plan, level: usize, shown: &Shown) -> Option<Views> {
    let board = board(plan)?;
    let unit = unit(&board);
    let [x, y, _] = board.world([0.; 3]);
    let floors = shown.storeys.len().max(1);
    let set = table(site, plan, floors, shown.dark);
    let room = MODEL_BUDGET - set.len();
    let origin = |floor: usize| [x, y, BASE + LIFT - floor as f32 * WALL_HEIGHT * unit];
    let (whole, some) = shown.on_table(room);
    let view = |alone: bool, of: &[Part], keep: &dyn Fn(&Part) -> bool| {
        let origin = origin(if alone { level } else { 0 });
        let kept = of.iter().filter(|p| keep(p)).flat_map(still);
        let (mut parts, strange): (Vec<_>, Vec<_>) = kept.partition(|p| proven(p.prop.model));
        let all = parts.len();
        parts.sort_by_key(|p| p.order());
        // The timber in the piers of an open floor shows less than its walls.
        if alone && all > room {
            parts.sort_by_key(|p| (p.kind == Kind::Core, p.order()));
        }
        // Half a flight of stairs would end in the air.
        let steps = |p: &&Part| some.is_some() && p.kind == Kind::Stair;
        let broken = parts.iter().skip(room).filter(steps).map(|p| p.level);
        let broken: Vec<_> = broken.collect();
        if let Some(cut) = parts.get(room).copied() {
            parts.truncate(room);
            // One bedside table looks like a mistake, so its pair goes too.
            let same = |p: &Part| {
                (p.level, p.order(), p.prop.model) == (cut.level, cut.order(), cut.prop.model)
            };
            while cut.kind == Kind::Furniture && cut.turn > 0 && parts.last().is_some_and(same) {
                parts.pop();
            }
        }
        parts.retain(|p| p.kind != Kind::Stair || !broken.contains(&p.level));
        let left_out = all - parts.len();
        let house = parts.iter().map(|p| placed(site, &p.prop, origin, unit));
        let all = set.iter().copied().chain(house).collect();
        (all, left_out, strange.len())
    };
    let (open, a, c) = view(true, &shown.parts, &|p| {
        let open = !matches!(p.kind, Kind::Roof | Kind::Ceiling | Kind::Hung);
        p.level == level && open && p.seen != Seen::House
    });
    // A roof is 1 mm thick at this scale, and the game draws the top of a lamp
    // through it.
    let Rect { min, max } = plan.house;
    let inside = |at: [f32; 3]| (0..2).all(|i| (min[i]..=max[i]).contains(&at[i]));
    let roofed = |p: &Part| p.level + 1 == floors || !inside(p.prop.at);
    let (whole, b, d) = view(false, &whole, &|p| p.kind != Kind::Hung || !roofed(p));
    let high = some.unwrap_or(floors);
    let glow = |floor: usize, l: &Lamp| {
        let origin = origin(floor);
        Glow {
            at: site.point(std::array::from_fn(|i| origin[i] + l.at[i] * unit)),
            color: l.color,
            range: l.range * unit,
            // The light on a wall goes with the square of the distance.
            power: l.power * l.tone * unit * unit,
        }
    };
    let here = shown.lamps.iter().filter(|l| l.level == level);
    Some(Views {
        open,
        whole,
        canopy: [canopy(site, plan, 1)?, canopy(site, plan, high)?],
        lamps: [
            here.map(|l| glow(level, l)).collect(),
            (shown.lamps.iter().filter(|l| l.level < high))
                .map(|l| glow(0, l))
                .collect(),
        ],
        left_out: [a, b],
        unproven: [c, d],
        floors: some,
    })
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::super::mansionplan::{
        Axis, Design, Room, RoomDoor, RoomId, RoomKind, Row, Side,
        edit::{Edge, Layout, Placement, RoomChoice, Windows},
    };
    use super::super::super::mansiontrial::{Style, generated, set_models, shown};
    use super::*;

    const ORIGIN: Site = Site {
        floor: [0.; 3],
        yaw: 0.,
    };

    fn drawn_room(i: usize, x: f32, y: f32, w: f32, h: f32, edge: Edge) -> Placement {
        let mut spec = Design::default().left[0].front;
        spec.door = RoomDoor::Single;
        Placement {
            room: Room {
                id: RoomId {
                    side: Side::Left,
                    pair: i,
                    row: Row::Front,
                },
                floor: Rect::between([x, y], [x + w, y + h]),
                spec,
            },
            door_edge: edge,
            offset_m: 0.,
            choice: RoomChoice::default(),
        }
    }

    #[test]
    fn upper_house_keeps_all_corners_clear_of_the_hud_without_the_driveway() {
        let mut layout = Layout::blank(28, 18, Design::default().garage);
        layout.upstairs = true;
        let plan = layout.plan().unwrap();
        let table = board(&plan).unwrap();
        let (eye, _, lens) = upper_view(&plan).unwrap();
        assert!(lens < 63.);
        let f = 360. / (0.5 * lens).to_radians().tan();
        for x in [plan.house.min[0], plan.house.max[0]] {
            for y in [plan.house.min[1], plan.house.max[1]] {
                let [mx, my, _] = table.world([x, y, 0.]);
                let along = (my - eye[1]) * 0.96 - (mx - eye[0]) * 0.28;
                let right = (mx - eye[0]) * 0.96 + (my - eye[1]) * 0.28;
                for z in [BASE, BASE + HEIGHT] {
                    let depth = 0.6 * along + 0.8 * (eye[2] - z);
                    let up = 0.8 * along - 0.6 * (eye[2] - z);
                    assert!((36.0..684.0).contains(&(360. - f * up / depth)));
                    for w in [960., 1280.] {
                        assert!((24.0..w - 316.).contains(&(w * 0.5 + f * right / depth)));
                    }
                }
            }
        }
    }

    #[test]
    fn room_view_keeps_all_wall_corners_clear_of_the_control_panel() {
        for (x, y, w, d, edge) in [
            (-12., 4., 8., 6., Edge::Front),
            (-10., 4., 3., 3., Edge::Front),
            (7., 10., 4., 6., Edge::Front),
            (-12., 4., 8., 6., Edge::Left),
            (-12., 4., 8., 6., Edge::Right),
            (-12., 4., 6., 8., Edge::Rear),
        ] {
            let mut layout = Layout::blank(28, 18, Design::default().garage);
            layout.rooms.push(drawn_room(0, x, y, w, d, edge));
            let ground = layout.plan().unwrap();
            let (eye, aim, lens) = room_view(&ground, 0).unwrap();
            assert!((10.0..=70.0).contains(&lens));
            let (axis, sign) = ground.rooms[0].inward(&ground).unwrap();
            let run = sign * (aim[axis] - eye[axis]);
            assert!(run > 0.);
            assert_eq!(eye[1 - axis], aim[1 - axis]);
            let angle = run.atan2(eye[2] - aim[2]).to_degrees();
            if [w, d][axis] >= 8. {
                assert!((angle - 20.).abs() < 0.01);
            } else if d == 3. {
                assert!(angle < 10.);
            }
            layout.upstairs = true;
            let upper = layout.plan().unwrap();
            assert_eq!(room_view(&upper, 0), Some((eye, aim, lens)));
            let table = board(&upper).unwrap();
            for site in [
                ORIGIN,
                Site {
                    floor: [-1054.53, -1050.52, 1.74],
                    yaw: 160.,
                },
            ] {
                let [ex, ey, ez] = site.point(eye);
                let [ax, ay, az] = site.point(aim);
                let forward = (ax - ex).hypot(ay - ey);
                let distance = forward.hypot(ez - az);
                let (s, c) = (forward / distance, (ez - az) / distance);
                let (fx, fy) = ((ax - ex) / forward, (ay - ey) / forward);
                let focal = 360. / (0.5 * lens).to_radians().tan();
                for u in [x, x + w] {
                    for v in [y, y + d] {
                        for z in [BASE, BASE + HEIGHT] {
                            let [tx, ty, _] = table.world([u, v, 0.]);
                            let [px, py, pz] = site.point([tx, ty, z]);
                            let right = (px - ex) * fy - (py - ey) * fx;
                            let along = (px - ex) * fx + (py - ey) * fy;
                            let depth = (ez - pz) * c + along * s;
                            assert!(depth > 1.);
                            let row = 360. - focal * (along * c - (ez - pz) * s) / depth;
                            assert!((36.0..684.0).contains(&row));
                            for width in [960., 1280.] {
                                let column = width * 0.5 + focal * right / depth;
                                // The 720p overlay takes 266 px plus its 26 px inset.
                                assert!((24.0..width - 316.).contains(&column));
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn room_view_rejects_empty_invalid_or_oversize_targets() {
        let mut draft = Layout::blank(28, 18, Design::default().garage);
        assert!(room_view(&draft.plan().unwrap(), 0).is_none());
        draft
            .rooms
            .push(drawn_room(0, -10., 4., 6., 5., Edge::Front));
        let mut plan = draft.plan().unwrap();
        assert!(room_view(&plan, 1).is_none());
        let original = plan.rooms[0].floor;
        let first = room_view(&plan, 0).unwrap();
        plan.rooms[0].floor.max[0] += 1.;
        assert_ne!(room_view(&plan, 0).unwrap(), first);
        for x in [original.min[0], f32::NAN, 100.] {
            plan.rooms[0].floor.max[0] = x;
            assert!(room_view(&plan, 0).is_none());
        }
    }

    /// The object scout saw these with water, fire or a glow in the air. On
    /// the table that would be as large as at the house.
    fn moves(p: &Piece) -> bool {
        [
            FOUNTAIN,
            "prop_am_garden_jet_fountain_01a",
            "prefab_poolside_jet_silver",
            "prefab_poolside_jet_bronze",
            "prop_am_firepit_01a",
            "prop_am_firepit_03a",
            "prop_am_firepit_05a",
            "prop_am_firepit_06a",
            "prop_am_patio_heater_03a",
        ]
        .iter()
        .any(|name| p.model == mm3(name))
    }

    /// As many floors as are sold, with six rooms on each.
    pub(in super::super) fn high(w: u8, d: u8, bays: u8, windows: Windows) -> Vec<Layout> {
        const KINDS: [RoomKind; 6] = [
            RoomKind::Living,
            RoomKind::Kitchen,
            RoomKind::Dining,
            RoomKind::Library,
            RoomKind::Bedroom,
            RoomKind::Study,
        ];
        let half = f32::from(w) * 0.5;
        let rows = [0., 1., 2., 3.].map(|n| (f32::from(d) * n / 3.).round());
        let floor = |level: usize| {
            let mut l = Layout::blank(w, d, Design::default().garage).with_bays(bays);
            l.upstairs = level > 0;
            l.windows = [windows; 4];
            for (i, kind) in KINDS.into_iter().enumerate() {
                // The way in from the garage.
                if bays > 0 && level == 0 && i == 4 {
                    continue;
                }
                let [y, end] = [rows[i % 3], rows[i % 3 + 1]];
                let (x, edge) = if i < 3 {
                    (-half, Edge::Right)
                } else {
                    (4., Edge::Left)
                };
                let mut p = drawn_room(i, x, y, half - 4., end - y, edge);
                p.room.spec.kind = kind;
                l.rooms.push(p);
            }
            l
        };
        (0..super::super::SOLD_FLOORS).map(floor).collect()
    }

    /// Every window which the board shows has its glass at the height of the
    /// eyes.
    fn windows<'a>(what: &str, house: &Shown, level: usize, glass: impl Iterator<Item = &'a Part>) {
        let glass: Vec<_> = glass.filter_map(Part::bounds).collect();
        for r in &house.storeys[level].glass {
            let along = usize::from(r[3] - r[1] > r[2] - r[0]);
            for part in [0.05, 0.25, 0.5, 0.75, 0.95] {
                let mut at = [r[0] + r[2], r[1] + r[3], 0.].map(|v| v * 0.5);
                at[along] = r[along] + (r[along + 2] - r[along]) * part;
                at[2] = level as f32 * WALL_HEIGHT + 1.6;
                let on = |[a, b]: &[[f32; 3]; 2]| {
                    (0..3).all(|i| a[i] - 0.1 < at[i] && at[i] < b[i] + 0.1)
                };
                assert!(glass.iter().any(on), "{what}: no glass at {at:?} of {r:?}");
            }
        }
    }

    /// What the model of the whole house shows has no hole and nothing over it,
    /// and as many floors stand there as fit. Returns how many.
    fn whole_floors(what: &str, layouts: &[Layout], house: &Shown) -> usize {
        let plan = layouts[0].plan().unwrap();
        let views = views(ORIGIN, &plan, 0, house).unwrap();
        assert!(views.whole.len() <= MODEL_BUDGET, "{what}");
        let room = MODEL_BUDGET - table(ORIGIN, &plan, layouts.len(), house.dark).len();
        let (kept, some) = house.on_table(room);
        assert_eq!(some, views.floors, "{what}");
        let floors = some.unwrap_or(layouts.len());
        assert!((1..=layouts.len()).contains(&floors), "{what}: {floors}");
        let plain = |p: &&Part| p.plain();
        let needs = kept.iter().filter(plain).count();
        println!(
            "{what}: {floors} of {} floors, {needs} pieces of {room}",
            layouts.len()
        );
        assert!(
            needs <= room,
            "{what}: {needs} of {room} for {floors} floors"
        );

        // On the table stands what was chosen.
        let board = board(&plan).unwrap();
        let [x, y, _] = board.world([0.; 3]);
        let stands = |p: &Part| {
            let p = placed(ORIGIN, &p.prop, [x, y, BASE + LIFT], unit(&board));
            views.whole.contains(&p)
        };
        let gone = kept.iter().filter(plain).find(|p| !stands(p));
        assert!(gone.is_none(), "{what}: {gone:x?}");
        for level in 0..layouts.len() {
            let steps = kept
                .iter()
                .filter(|p| (p.level, p.kind) == (level, Kind::Stair));
            let seen = steps.clone().filter(|p| stands(p)).count();
            let whole = seen == 0 || seen == steps.count();
            assert!(
                whole || some.is_none(),
                "{what}: {seen} steps on floor {level}"
            );
        }
        let lamps = house.lamps.iter().filter(|l| l.level < floors).count();
        assert_eq!(views.lamps[1].len(), lamps, "{what}");

        // All of the outside and the roof, and every floor which is not under
        // another one.
        let last = |p: &Part| some.is_some() && p.level + 1 == floors;
        for p in house.parts.iter().filter(|p| p.level < floors) {
            let here = match p.kind {
                Kind::Outside => true,
                Kind::Roof => !last(p),
                Kind::Floor => {
                    let [a, b] = p.bounds().unwrap();
                    let over = kept
                        .iter()
                        .filter(|q| (q.level, q.kind) == (p.level, p.kind));
                    let mut over = over.filter_map(Part::bounds);
                    let under = |[c, d]: [[f32; 3]; 2]| {
                        (0..2).all(|i| c[i] < a[i] + 0.03 && b[i] < d[i] + 0.03)
                    };
                    assert!(
                        over.any(under),
                        "{what}: a hole in floor {} at {a:?}",
                        p.level
                    );
                    continue;
                }
                _ => continue,
            };
            assert_eq!(kept.contains(p), here, "{what}: {p:?}");
        }
        for level in 0..floors {
            let glass = kept.iter().filter(|p| p.kind == Kind::Glass);
            windows(&format!("{what} whole"), house, level, glass);
        }
        // The same for the model of each floor. It has all of its walls too.
        for (level, l) in layouts.iter().enumerate() {
            let plan = l.plan().unwrap();
            let views = super::views(ORIGIN, &plan, level, house).unwrap();
            let map = super::board(&plan).unwrap();
            let [x, y, _] = map.world([0.; 3]);
            let unit = unit(&map);
            let at = [x, y, BASE + LIFT - level as f32 * WALL_HEIGHT * unit];
            let here = house.parts.iter();
            let here = here.filter(|p| p.level == level && p.seen != Seen::House);
            let open = here.filter(|p| views.open.contains(&placed(ORIGIN, &p.prop, at, unit)));
            let glass = open.clone().filter(|p| p.kind == Kind::Glass);
            windows(&format!("{what} open"), house, level, glass);
            // A full table goes without timber in its piers and without what
            // stands beside the main pieces of a room. Furniture which nobody
            // has seen at this size is never there.
            let stays = |p: &&Part| match p.kind {
                Kind::Outside | Kind::Glass | Kind::Floor | Kind::Stair | Kind::Inside => true,
                Kind::Furniture => {
                    p.turn == 0 && p.prop.model != mm3(FOUNTAIN) && proven(p.prop.model)
                }
                _ => false,
            };
            let all = house.parts.iter();
            let all = all.filter(|p| p.level == level && p.seen != Seen::House);
            let [all, seen] = [all.filter(stays).count(), open.filter(stays).count()];
            assert_eq!(seen, all, "{what}: floor {level}");
        }

        if some.is_some() {
            let open = [Kind::Roof, Kind::Ceiling, Kind::Hung, Kind::Stair];
            for p in &kept {
                assert!(p.level < floors, "{what}: {p:?}");
                assert!(!last(p) || !open.contains(&p.kind), "{what}: {p:?}");
                let top = p.bounds().map_or(p.prop.at[2], |b| b[1][2]);
                let most = floors as f32 * WALL_HEIGHT + 0.31;
                assert!(top < most, "{what}: {top} m, {p:?}");
            }
            // One floor more has no place.
            let next = house.parts.iter().filter(|p| {
                let roof = p.kind == Kind::Roof && last(p);
                p.plain() && p.seen != Seen::House && (roof || p.level == floors)
            });
            assert!(needs + next.count() > room, "{what}: {floors} floors");
        }
        floors
    }

    #[test]
    fn a_house_too_high_for_the_table_stands_there_up_to_a_whole_floor() {
        let classic = Some(Style::Classic);
        let dark = Some(Style::DarkClub);
        let marble = Some(Style::LightMarble);
        let cases = [
            (24, 28, 0, Windows::Some, classic, 5),
            (24, 28, 3, Windows::Some, classic, 5),
            (24, 28, 3, Windows::Some, dark, 5),
            (36, 24, 3, Windows::Some, None, 5),
            (48, 32, 0, Windows::Some, marble, 5),
            (24, 28, 3, Windows::Most, None, 5),
            (28, 18, 0, Windows::Most, marble, 5),
            (24, 28, 0, Windows::Some, classic, 3),
        ];
        let found = std::thread::scope(|s| {
            let one = |(w, d, bays, windows, style, floors)| {
                let mut layouts = high(w, d, bays, windows);
                layouts.truncate(floors);
                for l in &mut layouts {
                    l.choice.style = style;
                }
                let what = format!("{w} x {d} m, {windows:?}, {bays} bays, {style:?}");
                let house = shown(&layouts);
                assert!(house.refused.is_none(), "{what}: {:?}", house.refused);
                whole_floors(&what, &layouts, &house)
            };
            let all = cases.map(|c| s.spawn(move || one(c)));
            all.map(|t| t.join().unwrap())
        });
        println!("{found:?} floors");
        // The rule is tried where it is tight, and one high house fits.
        assert!(found[..6].iter().all(|&n| n < 5), "{found:?}");
        assert_eq!(found[6], 5);
    }

    /// Every drawing with every style, the way the desk shows it.
    #[test]
    fn every_model_finds_a_place_among_the_pieces_of_the_table() {
        use super::super::draw::STYLES;
        let mut most = [0; 2];
        let mut cut = 0;
        let mut all = 0;
        let mut high = 0;
        for (seed, mut layouts) in generated() {
            for &style in STYLES {
                for l in &mut layouts {
                    l.choice.style = style;
                }
                let house = shown(&layouts);
                for (level, l) in layouts.iter().enumerate() {
                    let views = views(ORIGIN, &l.plan().unwrap(), level, &house).unwrap();
                    assert!(views.open.len() <= MODEL_BUDGET && views.whole.len() <= MODEL_BUDGET);
                    assert!(!views.open.iter().chain(&views.whole).any(moves));
                    most = [
                        most[0].max(views.open.len()),
                        most[1].max(views.whole.len() + views.left_out[1]),
                    ];
                    cut += usize::from(views.left_out[1] > 0);
                    all += 1;
                    // SET_OBJECT_SCALE does nothing for a scale of 1.
                    let set =
                        table(ORIGIN, &l.plan().unwrap(), house.storeys.len(), house.dark).len();
                    let scales = [&views.open, &views.whole].map(|v| v[set..].iter());
                    assert!(
                        scales
                            .into_iter()
                            .flatten()
                            .all(|p| p.scale > 0. && p.scale < 1.)
                    );
                }
                let floors = whole_floors(&format!("seed {seed}, {style:?}"), &layouts, &house);
                high += usize::from(floors < layouts.len());
            }
        }
        println!(
            "open {} whole {} with {cut} of {all} cut, {high} without their top floors",
            most[0], most[1]
        );
    }

    #[test]
    fn ground_ends_3_m_beside_the_plot_and_is_never_narrow() {
        let mut ends = [0; 3];
        let mut small = Layout::blank(6, 12, Design::default().garage);
        small.garage.bays = 0;
        let drawings = generated().into_iter().chain([(0, vec![small])]);
        for (seed, layouts) in drawings {
            let plan = layouts[0].plan().unwrap();
            let map = board(&plan).unwrap();
            let (area, shore) = plot(&plan, layouts.len()).unwrap();
            // Or further, up to 8 cm past the last mirrored lamp.
            let (mut least, mut most) = (0_f32, 0_f32);
            for [x, _] in spots(&plan, layouts.len()) {
                (least, most) = (least.min(x - 0.08), most.max(x + 0.08));
            }
            let low = map.world([plan.bounds.min[0] - 3., 0., 0.])[0].min(least);
            let high = map.world([plan.bounds.max[0] + 3., 0., 0.])[0].max(most);
            assert!(least > -1.1 && most < 1.1, "seed {seed}: {least} {most}");
            assert!((area.min[0] - low.clamp(-1.1, -0.65)).abs() < 1e-5);
            assert!((area.max[0] - high.clamp(0.65, 1.1)).abs() < 1e-5);
            assert_eq!([area.min[1], area.max[1]], [-0.643, 0.643]);
            let end = usize::from(high > 0.65) + usize::from(high > 1.1);
            ends[end] += 1;
            // The plot itself never reaches over the ground.
            for i in 0..2 {
                let [a, b] =
                    [plan.bounds.min, plan.bounds.max].map(|p| map.world([p[0], p[1], 0.])[i]);
                assert!(
                    area.min[i] < a - 0.02 && b + 0.02 < area.max[i],
                    "seed {seed}: {a} {b} {area:?}"
                );
            }
            // Wide enough to see, and all of it behind the plot.
            let garden = map.world([0., plan.bounds.max[1], 0.])[1];
            assert!(
                shore > 0.03 && area.max[1] - shore > garden - 1e-5,
                "seed {seed}: {shore}"
            );
        }
        assert!(ends.iter().all(|&n| n > 0), "{ends:?}");
    }

    /// Whatever else a full table goes without.
    #[test]
    fn the_whole_model_always_has_the_chosen_garden() {
        use super::super::super::mansiontrial::Garden;
        use super::super::draw::GARDENS;
        let mut stand = [0; 5];
        let (mut cut, mut fountains) = (0, 0);
        for (seed, mut layouts) in generated().into_iter().step_by(4) {
            for (i, &garden) in GARDENS.iter().enumerate() {
                for l in &mut layouts {
                    l.choice.garden = garden;
                }
                let house = shown(&layouts);
                if house.refused.is_some() {
                    continue;
                }
                let plan = layouts[0].plan().unwrap();
                let views = views(ORIGIN, &plan, 0, &house).unwrap();
                let deep = plan.house.max[1] - plan.house.min[1];
                let terrace =
                    |p: &&Part| p.level == 0 && p.kind == Kind::Furniture && p.prop.at[1] > deep;
                let own = house.parts.iter().filter(terrace);
                let board = board(&plan).unwrap();
                let [x, y, _] = board.world([0.; 3]);
                let here = |p: Part| placed(ORIGIN, &p.prop, [x, y, BASE + LIFT], unit(&board));
                let own: Vec<_> = own.flat_map(still).map(here).collect();
                // All of it, but for what nobody has seen at this size yet.
                for p in &own {
                    let stands = views.whole.contains(p);
                    assert_eq!(stands, proven(p.model), "seed {seed} {garden:?}");
                }
                assert!(own.is_empty() || garden != Some(Garden::Bare));
                assert!(!views.whole.iter().any(moves), "seed {seed} {garden:?}");
                let of = |name: &str| {
                    let all = own.iter().filter(|p| p.model == mm3(name));
                    all.copied().collect::<Vec<_>>()
                };
                let bowls = [of(BOWL), of(BALUSTER)].concat();
                if let [low, high, tip] = bowls[..] {
                    // One over the other. The foot of the lowest ends in the
                    // top of the table.
                    assert!(garden == Some(Garden::Fountain));
                    let over = |p: Piece| p.at[..2] == tip.at[..2];
                    assert!(over(low) && over(high));
                    let top = |p: Piece, high: f32| p.at[2] + high * p.scale;
                    let tops = [top(low, 0.698), top(high, 0.698), top(tip, 0.779)];
                    assert!(tops[0] < tops[1] && tops[1] < tops[2]);
                    assert!(high.at[2] < tops[0] && tip.at[2] < tops[1]);
                    assert!(low.at[2] > TOP - 0.02, "{low:?}");
                    fountains += 1;
                } else {
                    assert!(bowls.is_empty());
                }
                stand[i] += usize::from(!own.is_empty());
                cut += usize::from(views.left_out[1] > 0);
            }
        }
        println!("{GARDENS:?} seen {stand:?}, {cut} models cut");
        assert!(stand[..4].iter().all(|&n| n > 5) && stand[4] == 0 && cut > 0);
        assert!(fountains > 5);
    }

    #[test]
    fn no_lamp_hangs_right_under_a_roof_of_the_whole_model() {
        let (mut hidden, mut cut, mut seen) = (0, 0, 0);
        for (seed, layouts) in generated() {
            let mut house = shown(&layouts);
            // Where one hangs does not depend on whether it may.
            for p in house.parts.iter_mut().filter(|p| p.kind == Kind::Hung) {
                p.prop.model = mm3("prop_am_candelabra_01a");
            }
            let plan = layouts[0].plan().unwrap();
            let views = views(ORIGIN, &plan, 0, &house).unwrap();
            let board = board(&plan).unwrap();
            let [x, y, _] = board.world([0.; 3]);
            let own = |p: &Part| placed(ORIGIN, &p.prop, [x, y, BASE + LIFT], unit(&board));
            let of = |kind: Kind| house.parts.iter().filter(move |p| p.kind == kind);
            for lamp in of(Kind::Hung) {
                let at = lamp.prop.at;
                if !views.whole.contains(&own(lamp)) {
                    // A lamp between two floors is the first to go from a model
                    // with too many pieces.
                    match views.left_out[1] {
                        0 => hidden += 1,
                        _ => cut += 1,
                    }
                    continue;
                }
                seen += 1;
                // The next roof is a storey higher, 0.1 m on the table. The
                // one of a terrace only begins at the wall.
                let roofs = of(Kind::Roof).map(|r| r.prop.at);
                let roofs = roofs.filter(|r| r[1] > 0. && r[1] < plan.house.max[1]);
                let near = roofs
                    .filter(|r| (r[0] - at[0]).hypot(r[1] - at[1]) < 3.)
                    .map(|r| r[2] - at[2]);
                let near = near.fold(f32::MAX, f32::min);
                assert!(near > 2., "seed {seed}: a roof {near} m over {at:?}");
            }
        }
        println!("{hidden} lamps hidden, {cut} in cut models, {seen} seen between two floors");
        assert!(hidden > 50 && seen > 0);
    }

    /// Row and column of a point of the house at 720 lines, from the middle of
    /// a screen of any width.
    fn seen((eye, aim, lens): Pose, at: Point) -> [f32; 2] {
        let to: Point = std::array::from_fn(|i| aim[i] - eye[i]);
        let flat = to[0].hypot(to[1]);
        let long = flat.hypot(to[2]);
        let f = 360. / (0.5 * lens).to_radians().tan();
        let [dx, dy, dz]: Point = std::array::from_fn(|i| at[i] - eye[i]);
        let depth = (dx * to[0] + dy * to[1] + dz * to[2]) / long;
        assert!(depth > 0.3, "{at:?}");
        let right = (dx * to[1] - dy * to[0]) / flat;
        let along = (dx * to[0] + dy * to[1]) / flat;
        let up = (dz * flat - along * to[2]) / long;
        [360. - f * up / depth, f * right / depth]
    }

    fn clear(view: Pose, at: Point, why: &str) {
        let [row, column] = seen(view, at);
        assert!((20.0..700.0).contains(&row), "{why}: row {row}");
        for screen in [960., 1280.] {
            let column = screen * 0.5 + column;
            assert!((24.0..screen - 316.).contains(&column), "{why}: {column}");
        }
    }

    const SIZES: [(u8, u8); 6] = [(6, 12), (14, 12), (18, 18), (30, 16), (30, 30), (60, 40)];

    #[test]
    fn the_garden_is_seen_from_close_by_and_clear_of_the_hud() {
        for ((w, d), bays) in SIZES.into_iter().flat_map(|s| [(s, 0), (s, 3)]) {
            let mut layout = Layout::blank(w, d, Design::default().garage);
            layout.garage.bays = bays;
            let plan = layout.plan().unwrap();
            let table = board(&plan).unwrap();
            let unit = unit(&table);
            let view @ (eye, aim, _) = garden_view(&plan).unwrap();
            // Behind the table, over it and in front of the wall of the room.
            assert!(
                eye[1] > 0.62 && eye[1] < 2.5 && eye[2] > TOP + 0.35,
                "{eye:?}"
            );
            // Under the edge of the terrace roof to the foot of the glass.
            let slope = (eye[2] - aim[2]) / (eye[0] - aim[0]).hypot(eye[1] - aim[1]);
            assert!(slope < 0.5, "{slope}");
            let (house, middle) = (plan.house, plan.house.center()[0]);
            let half = 5.8_f32.min(middle - house.min[0]);
            for x in [middle - half, middle + half] {
                for y in [house.max[1], plan.bounds.max[1]] {
                    for z in [0., WALL_TOP] {
                        let [px, py, _] = table.world([x, y, 0.]);
                        let why = format!("{w}x{d} {bays}");
                        clear(view, [px, py, BASE + z * unit], &why);
                    }
                }
            }
            // The whole house took 2.3 m of tub on less than half of this.
            let y = (house.max[1] + plan.bounds.max[1]) * 0.5;
            let tub = [-1.15, 1.15].map(|x| {
                let [px, py, _] = table.world([middle + x, y, 0.]);
                seen(view, [px, py, BASE])[1]
            });
            let wide = tub[0] - tub[1];
            println!("{w}x{d} {bays}: a tub is {wide:.0} of 720 lines wide");
            assert!(wide > 45. || w == 60, "{w}x{d} {bays}: {wide}");
        }
    }

    #[test]
    fn the_street_side_is_seen_whole_and_clear_of_the_hud() {
        let mut far = 0;
        for ((w, d), bays) in SIZES.into_iter().flat_map(|s| [(s, 0), (s, 3)]) {
            let mut layout = Layout::blank(w, d, Design::default().garage);
            layout.garage.bays = bays;
            let plan = layout.plan().unwrap();
            let table = board(&plan).unwrap();
            for floors in 1..=3 {
                for high in heights(&plan, floors).unwrap() {
                    let Some(view) = street_view(&plan, high) else {
                        far += 1;
                        assert!(w >= 30, "{w}x{d} {bays} {floors}");
                        continue;
                    };
                    // Over the head of a player who stands at the table, or
                    // in front of it.
                    let eye = view.0;
                    assert!((-1.15..-0.62).contains(&eye[1]) && eye[2] > 1.6, "{eye:?}");
                    for x in [plan.house.min[0], plan.house.max[0]] {
                        for y in [plan.house.min[1], plan.house.max[1]] {
                            for z in [BASE, BASE + high] {
                                let [px, py, _] = table.world([x, y, 0.]);
                                clear(view, [px, py, z], &format!("{w}x{d} {bays} {floors}"));
                            }
                        }
                    }
                }
            }
        }
        println!("{far} of 72 houses are too large to be seen from near");
        assert!(far < 30);
    }

    /// The game keeps some models, or parts of them, at their full size.
    #[test]
    fn only_furniture_which_was_seen_at_this_size_stands_on_the_table() {
        let layouts = [Layout::blank(28, 18, Design::default().garage)];
        let plan = layouts[0].plan().unwrap();
        let mut house = shown(&layouts);
        let mut part = house.parts[0];
        let set = table(ORIGIN, &plan, 1, house.dark).len();
        (part.level, part.kind, part.seen) = (0, Kind::Furniture, Seen::Always);
        let all = set_models();
        let mut stands = Vec::new();
        for name in &all {
            part.prop.model = mm3(name);
            house.parts = vec![part; 2];
            let views = views(ORIGIN, &plan, 0, &house).unwrap();
            let there = [&views.open, &views.whole].map(|v| v.len() - set);
            assert_eq!(views.left_out, [0, 0], "{name}");
            assert_eq!(views.unproven, there.map(|n| 2 - n), "{name}");
            match there {
                [2, 2] => stands.push(*name),
                [0, 0] => {}
                _ => panic!("{name}: {there:?}"),
            }
        }
        println!("{} of {} models of the sets", stands.len(), all.len());
        assert!(stands.len() * 2 > all.len());
        // Life-size there in HomeScout 20261223-142954-727 or 150257-008: all of
        // it, the bulb, the screen, a strip of light, the cup.
        for name in [
            "mint_sink_unit_03a",
            "prop_am_light_table_box_02a",
            "prop_am_light_table_task_banker_01a",
            "prop_am_gym_treadmill_01a",
            "prop_am_exercise_bike_01a",
            "prop_am_fridge_nb15b_hot1b_01a",
            "prop_am_jewel_counter_w_01a",
            "mint_vip_lounge_table_sb01_clb1b_01a",
            "prop_am_excon_gold_cup_01a",
        ] {
            assert!(!proven(mm3(name)), "{name}");
        }
    }

    /// A wall, a floor, a pane or a step which may not stand there would leave
    /// a hole in the model.
    #[test]
    fn nothing_but_furniture_and_ceilings_is_kept_off_the_table() {
        use super::super::draw::STYLES;
        let mut off = std::collections::BTreeMap::new();
        for (seed, mut layouts) in generated() {
            for &style in STYLES {
                for l in &mut layouts {
                    l.choice.style = style;
                }
                for p in shown(&layouts).parts.iter().flat_map(still) {
                    if !proven(p.prop.model) {
                        let kind = format!("{:?}", p.kind);
                        let first = (0, format!("seed {seed} {style:?}"));
                        off.entry((kind, p.prop.model)).or_insert(first).0 += 1;
                    }
                }
            }
        }
        for ((kind, model), (n, first)) in &off {
            println!("{kind} {model:#x} {n} times, first in {first}");
        }
        let may = ["Furniture", "Hung", "Ceiling"];
        assert!(off.keys().all(|(kind, _)| may.contains(&&**kind)));
    }

    /// The plain walls of a drawing which cannot be built are as long and as
    /// high as the ones of the plan.
    #[test]
    fn every_wall_of_a_refused_drawing_stands_whole_on_the_table() {
        let (mut houses, mut walls) = (0, 0);
        for (seed, layouts) in generated() {
            let house = shown(&layouts);
            if house.parts.iter().any(|p| p.kind == Kind::Glass) || house.refused.is_none() {
                continue;
            }
            houses += 1;
            for (level, l) in layouts.iter().enumerate() {
                let sheets = house.parts.iter();
                let sheets = sheets.filter(|p| (p.level, p.kind) == (level, Kind::Outside));
                let sheets: Vec<_> = sheets.map(|p| p.bounds().unwrap()).collect();
                for w in &l.plan().unwrap().walls {
                    let i = usize::from(w.axis == Axis::Y);
                    let count = ((w.high - w.low) / 0.25).ceil() as usize;
                    for n in 0..=count {
                        let along = w.low + (w.high - w.low) * n as f32 / count as f32;
                        for up in [0.1, 1.5, WALL_HEIGHT - 0.45] {
                            let mut at = [w.at, w.at, level as f32 * WALL_HEIGHT + up];
                            at[i] = along;
                            let on = |[a, b]: &[[f32; 3]; 2]| {
                                (0..3).all(|j| a[j] - 0.01 < at[j] && at[j] < b[j] + 0.01)
                            };
                            assert!(sheets.iter().any(on), "seed {seed}: no wall at {at:?}");
                        }
                    }
                    walls += 1;
                }
            }
        }
        println!("{walls} walls of {houses} refused drawings");
        assert!(houses > 0 && walls > 0);
    }

    #[test]
    fn a_full_table_goes_without_both_of_a_pair() {
        let mut layouts = vec![Layout::from_design(&Design::default()).unwrap()];
        layouts[0].rooms.clear();
        let mut house = shown(&layouts);
        let mut part = house.parts[0];
        house.parts.clear();
        let plan = layouts[0].plan().unwrap();
        let room = MODEL_BUDGET - table(ORIGIN, &plan, house.storeys.len(), house.dark).len();
        (part.level, part.kind) = (0, Kind::Inside);
        house.parts.resize(room - 1, part);
        let [one, two] = ["mint_table_side_01a", "prop_am_chair_stool_26a"].map(mm3);
        (part.kind, part.turn, part.prop.model) = (Kind::Furniture, 1, one);
        house.parts.extend([part; 2]);
        let left_out = |house: &Shown| views(ORIGIN, &plan, 0, house).unwrap().left_out;
        assert_eq!(left_out(&house), [2, 2]);
        // Two different pieces share no pair.
        house.parts[room].prop.model = two;
        assert_eq!(left_out(&house), [1, 1]);
        house.parts.pop();
        assert_eq!(left_out(&house), [0, 0]);
    }

    #[test]
    fn model_keeps_the_places_and_the_scale_of_the_house() {
        for site in [
            ORIGIN,
            Site {
                floor: [-1054.53, -1050.52, 1.74],
                yaw: 160.,
            },
        ] {
            for (seed, layouts) in generated().into_iter().take(12) {
                let house = shown(&layouts);
                for (level, l) in layouts.iter().enumerate() {
                    let plan = l.plan().unwrap();
                    let set = table(site, &plan, house.storeys.len(), house.dark).len();
                    let views = views(site, &plan, level, &house).unwrap();
                    let map = board(&plan).unwrap();
                    let mut parts: Vec<_> = house
                        .parts
                        .iter()
                        .filter(|p| p.level == level)
                        .filter(|p| !matches!(p.kind, Kind::Roof | Kind::Ceiling | Kind::Hung))
                        .filter(|p| p.seen != Seen::House)
                        .filter(|p| proven(p.prop.model))
                        .collect();
                    parts.sort_by_key(|p| p.order());
                    assert_eq!(views.open.len(), set + parts.len(), "seed {seed}");
                    for (q, p) in views.open[set..].iter().zip(parts) {
                        let [x, y, z] = p.prop.at;
                        let [u, v, _] = map.world([x, y, 0.]);
                        let up = map.world([0., 0., z - 4. * level as f32])[2];
                        let at = site.point([u, v, BASE + LIFT + up]);
                        assert!((0..3).all(|i| (q.at[i] - at[i]).abs() < 0.001));
                        assert_eq!(q.model, p.prop.model);
                        let turn = (q.heading - site.yaw - p.prop.heading).rem_euclid(360.);
                        assert!(turn < 0.01 || turn > 359.99);
                        assert!(
                            (q.scale - p.prop.scale * map.world([1., 0., 0.])[0]
                                + p.prop.scale * map.world([0.; 3])[0])
                                .abs()
                                < 1e-5
                        );
                    }
                    // The lamps are where the house has them, too.
                    let unit = map.world([1., 0., 0.])[0] - map.world([0.; 3])[0];
                    let here: Vec<_> = house.lamps.iter().filter(|l| l.level == level).collect();
                    assert_eq!(views.lamps[0].len(), here.len(), "seed {seed}");
                    assert_eq!(views.lamps[1].len(), house.lamps.len(), "seed {seed}");
                    for (q, l) in views.lamps[0].iter().zip(here) {
                        let [x, y, z] = l.at;
                        let [u, v, _] = map.world([x, y, 0.]);
                        let up = map.world([0., 0., z - 4. * level as f32])[2];
                        let at = site.point([u, v, BASE + LIFT + up]);
                        assert!((0..3).all(|i| (q.at[i] - at[i]).abs() < 0.001));
                        assert!((q.range / unit / l.range - 1.).abs() < 1e-3);
                        let power = q.power / (unit * unit);
                        assert!((power / l.power / l.tone - 1.).abs() < 1e-3);
                    }
                }
            }
        }
    }

    fn screen(site: Site, point: Point) -> [f32; 2] {
        let [ex, ey, ez] = site.point(DRAW_EYE);
        let (s, c) = site.yaw.to_radians().sin_cos();
        let (dx, dy) = (point[0] - ex, point[1] - ey);
        let x = dx * c + dy * s;
        let y = -dx * s + dy * c;
        let z = ez - point[2];
        let (tilt, down) = 0.01_f32.atan2(1.77).sin_cos();
        let depth = z * down + y * tilt;
        let focal = 360. / 26.5_f32.to_radians().tan();
        [
            640. + focal * x / depth,
            360. - focal * (y * down - z * tilt) / depth,
        ]
    }

    #[test]
    fn six_by_four_preview_tracks_the_wall_tops_in_the_drawing_view() {
        let mut layout = Layout::blank(28, 18, Design::default().garage);
        layout
            .rooms
            .push(drawn_room(0, -8., 0., 6., 4., Edge::Right));
        let plan = layout.plan().unwrap();
        let corners = [[-8., 0.], [-8., 4.], [-2., 4.], [-2., 0.]];
        // A pinhole camera at DRAW_EYE sees the wall tops here. They are
        // 3.52 m high at 42.1 mm to the metre, and the inner walls end as
        // high as the outer ones.
        let expected = [
            [227.56, 461.81],
            [227.80, 390.89],
            [334.11, 390.89],
            [333.93, 461.81],
        ];
        for site in [
            ORIGIN,
            Site {
                floor: [-1054.53, -1050.52, 1.74],
                yaw: 160.,
            },
        ] {
            let pins = markers(site, &plan, &corners);
            assert_eq!(pins.len(), corners.len());
            for (pin, [u, v]) in pins.iter().zip(expected) {
                let [x, y] = screen(site, pin.at);
                assert!((x - u).hypot(y - v) < 0.25, "{x}, {y} vs {u}, {v}");
            }
        }
    }

    #[test]
    fn drawn_corners_align_with_wall_tops_on_a_rotated_desk() {
        let site = Site {
            floor: [-1316.56, 2902.54, 10.42],
            yaw: 63.,
        };
        for (w, h) in [(28, 18), (40, 24)] {
            let mut layout = Layout::blank(w, h, Design::default().garage);
            layout.garage_y = f32::from(h) - 2.;
            layout.front_x = f32::from(w) * 0.5 - 2.;
            let plan = layout.plan().unwrap();
            let table = board(&plan).unwrap();
            let corners = [[layout.front_x, 0.], [1., 3.], [1., 3.], layout.house.max];
            let pins = markers(site, &plan, &corners);
            assert_eq!(pins.len(), corners.len());
            // The builder makes every wall of a storey this high.
            let top = table.world([0., 0., WALL_TOP])[2];
            for (i, pin) in pins.iter().enumerate() {
                assert_eq!(pin.model, mm3(MARKER));
                assert!(pin.at[2] - 0.023 > site.floor[2] + BASE + top);
                let [x, y, _] = table.world([corners[i][0], corners[i][1], 0.]);
                let pixel = screen(site, pin.at);
                let edge = screen(site, site.point([x, y, BASE + top]));
                assert!((0..2).all(|axis| (pixel[axis] - edge[axis]).abs() < 0.25));
                assert!(!pins[..i].contains(pin));
            }
        }
    }
}
