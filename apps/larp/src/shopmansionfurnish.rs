//! Full-size arrangements in metres. Each room uses its own saved entrance,
//! so moving a door or turning a room also turns the furniture. Nothing here
//! purchases a PandaKea item or writes to a player's furniture inventory.
use super::super::{
    furnitureplan::{self as catalog, Placement},
    mansionplan::{
        Entrance, Plan, Rect, Room, RoomKind,
        reef::{self, TANK},
        room_heading, walls,
    },
};
use super::{
    Extra, WALL_HEIGHT, mm3, refit,
    rooms::Model,
    sets,
    sheet::{self, Stone},
    world,
};

// Room-only fitting. This identifier never enters the shop or a saved plan.
const SCREEN: u16 = u16::MAX;
// IslandBuy 20261221-010935-161, measured with the screen deployed. It has the
// size of its model: the title keeps moving the box of a larger one, which then
// fits neither size (HomeScout 20261223-114347-974). The tower speakers need
// 40 mm on each side. Both the full-size room and its desk model use this
// off-centre mount.
pub(in super::super) mod projector {
    pub const MODEL: &str = "mint_projector_screen_01a";
    pub const MIN: [f32; 3] = [-1.3590012, -0.3408249, -1.65479];
    pub const MAX: [f32; 3] = [1.44629, 0.003906, 0.21392499];
    pub const SCALE: f32 = 1.;
    pub const X: f32 = -(MIN[0] + MAX[0]) * 0.5 * SCALE;
    pub const INSET: f32 = 0.23;
    pub const LIFT: f32 = 2.47 - MIN[2] * (SCALE - 1.);
}
const SPEAKER: u16 = 628;
const SOFA: u16 = 408;
const LOVESEAT: u16 = 457;
const QUEEN_BED: u16 = 221;
const NIGHTSTAND: u16 = 557;
const REFRIGERATOR: u16 = 68;
const STEEL_SINK: u16 = 503;
const RANGE: u16 = 71;
const COFFEE_TABLE: u16 = 409;
const SHELF: u16 = 52;
const BOOKS: u16 = 514;
const TABLE: u16 = 211;
const CHAIR: u16 = 118;
const SHELL_BOWL: u16 = 443;
const YACHT_TABLE: u16 = 389;
// Study corner, measured in IslandBuy 20261217-124333-428.
pub(super) const DESK: u16 = 609;
const STUDY_CHAIR: u16 = 610;
const TASK_LAMP: u16 = 611;
const LAPTOP: u16 = 613;
const FISH: &str = "prop_am_garden_ornament_fish_01a";
const TANK_SCALE: f32 = 3.25;
const FISH_SCALE: f32 = 0.155;
/// The bottom of the tank on its table over the finished floor.
const TABLE_TOP: f32 = 0.752;
const SCHOOL: [[f32; 4]; 1] = [[0., 0.14, 1.32, 180.]];
/// Three tropical fish on threads, a mobile. The pivot is its hook, and the
/// threads are lost in the water.
const ORNAMENTS: &str = "prop_am_orn_fish_01a";
const ORNAMENTS_MIN: [f32; 3] = [-0.7540, -0.1504, -2.4193];
const ORNAMENTS_MAX: [f32; 3] = [0.7270, 0.1805, 0.0327];
const ORNAMENTS_HIGH: f32 = ORNAMENTS_MAX[2] - ORNAMENTS_MIN[2];
/// In the tank on its table: across, back, height of the hook and yaw.
const HOOKS: [[f32; 4]; 2] = [[-0.62, -0.06, 1.80, 0.], [0.62, -0.10, 1.80, 180.]];
const HOOK_SCALE: f32 = 0.31;

// Wall tank, private props from IslandBuy 20261221-010935-161. One matte
// woven sheet stands behind the water.
// One marlin with nine tropical fish around it. Across the glass, back from
// the front pane and height are fractions of the case. The marlin has its
// middle at a height and swims at a yaw. The ornaments hang from the rim and
// reach down by their height.
const SHOAL: [(&str, [f32; 5]); 4] = [
    (FISH, [0.02, 0.42, 0.250, 0.62, 10.]),
    (ORNAMENTS, [0.33, 0.46, 0.560, 1., 172.]),
    (ORNAMENTS, [-0.32, 0.38, 0.590, 1., 8.]),
    (ORNAMENTS, [0.13, 0.80, 0.470, 1., 176.]),
];
/// Corals behind the driftwood of the case and under the fish. The boxes are
/// as loaded, and the pivot of each is its foot.
struct Coral {
    name: &'static str,
    min: [f32; 3],
    max: [f32; 3],
    /// Middle of the box across and back as for the fish, and its height as a
    /// share of the case.
    at: [f32; 2],
    high: f32,
}
/// Foot of the corals over the bottom of the case, as a share of its height.
/// The sand covers it.
const REEF: f32 = 0.08;
const CORALS: [Coral; 3] = [
    Coral {
        name: "veg_coral_purpleseafan_01",
        min: [-0.5474, -0.4482, -0.0591],
        max: [0.6567, 0.6152, 1.1235],
        at: [-0.30, 0.66],
        high: 0.42,
    },
    Coral {
        name: "veg_coral_pipesponge_01",
        min: [-0.4990, -0.8516, -0.0200],
        max: [0.8545, 0.6895, 1.3657],
        at: [0.32, 0.745],
        high: 0.38,
    },
    Coral {
        name: "veg_coral_searod_01",
        min: [-0.5361, -0.5879, -0.0229],
        max: [0.5366, 0.4312, 0.7261],
        at: [0.02, 0.62],
        high: 0.27,
    },
];
/// Fish without threads for the tank of a styled room. The tang is a relief
/// with a flat back, so it is only seen from the front.
const TANG: &str = "prop_am_house_wallart_07b";
const TANG_BOX: [[f32; 3]; 2] = [[-0.3218, -0.1191, -0.2612], [0.3198, 0.0029, 0.2656]];
const PERMIT: &str = "prop_am_trophy_fish_09a";
const PERMIT_BOX: [[f32; 3]; 2] = [[-0.3262, -0.0576, -0.1973], [0.3511, 0.0576, 0.1831]];
/// A silver mackerel, bent as in a turn. It looks right like the mahi-mahi.
const MACKEREL: &str = "prop_am_trophy_fish_08a";
#[cfg(test)]
const MACKEREL_BOX: [[f32; 3]; 2] = [[-0.9487, -0.2212, -0.4204], [0.6362, 0.0000, 0.1553]];
/// Fish over the corals, large and small, to the left and to the right and at
/// different depths. The tangs are small and swim at the back, behind the blue
/// pane, because they look painted from 1 m (HomeScout 20261222-125253-703).
/// Middle across the case, back from its front and up as
/// fractions of the case, then the scale in a case of the scale 10 and the yaw.
/// A house with few objects goes without the last one.
const LOOSE: [(&str, [f32; 5]); 6] = [
    (MAHI, [-0.014, 0.505, 0.577, 0.65, 6.]),
    (PERMIT, [0.273, 0.445, 0.499, 0.88, -8.]),
    (PERMIT, [0.377, 0.459, 0.382, 0.71, 170.]),
    (MACKEREL, [-0.309, 0.455, 0.695, 0.50, -6.]),
    (TANG, [0.020, 0.871, 0.780, 0.59, 8.]),
    (TANG, [-0.180, 0.892, 0.275, 0.50, -6.]),
];
/// The case on the table of a styled room, at its own size and open at the top.
/// Stones, driftwood and plants stand on its sand. The front is at -Y.
pub(super) const CASE: &str = "prop_am_terrarium_02a";
/// Its loaded bounds in metres: half its width, its front from its middle, and
/// its rim.
#[cfg(test)]
const CASE_HALF: f32 = 1.568;
pub(super) const CASE_FRONT: f32 = 0.281;
#[cfg(test)]
const CASE_HIGH: f32 = 0.778;
/// A mahi-mahi, yellow and green with a blue back. It looks the other way than
/// the permit at the same heading (catalogue pictures 20261222-032230-974).
const MAHI: &str = "prop_am_trophy_fish_02a";
#[cfg(test)]
const MAHI_BOX: [[f32; 3]; 2] = [[-0.712, -0.144, -0.329], [0.706, 0.144, 0.271]];
const SPONGE: &str = "veg_coral_pipesponge_01_ps";
const SPONGE_BOX: [[f32; 3]; 2] = [[-0.336, -0.253, -0.011], [0.260, 0.248, 0.554]];
/// Two large fish and one coral in this case: across from its middle, back
/// from its middle and up from its bottom, all in metres, then scale and yaw.
/// Seen from the front the first fish looks left and the second right, so they
/// swim to each other.
///
/// Read from the picture of the case (HomeScout 20261222-015655-269), its stones
/// and wood are at most 0.36 m high between -0.88 and -0.30 m and 0.30 m high
/// between 0.20 and 0.60 m, give or take 0.08 m.
///
/// The case has two turtles, one on the back of the other. They are 0.31 m high
/// between -0.21 and 0.20 m, and from -0.07 to 0.15 m back of its middle
/// (HomeScout 20261222-120233-351, plan11). The sponge stands around them with
/// its front 0.09 m before theirs. Its tubes are solid, where a fan is a net.
const FEW: [(&str, [f32; 5]); 3] = [
    (PERMIT, [0.56, 0.13, 0.55, 0.75, -4.]),
    (MAHI, [-0.55, 0.13, 0.53, 0.42, 6.]),
    (SPONGE, [0.02, 0.01, 0.05, 0.68, 0.]),
];
/// What the case stands on, with a grey marble top. The yacht table had an
/// olive one with a brown edge under the light of the tank. Enlarged to
/// 3.19 m, it is 2 cm wider than the case at both ends.
pub(super) const STAND: &Model = &sets::SIDEBOARD_WOOD_02A;
pub(super) const STAND_SCALE: f32 = 1.06;
/// Its top is as high as the lower edge of a wall tank and more, so a player who
/// stands looks through the middle of the front pane.
const STAND_TOP: f32 = 0.8999 * STAND_SCALE;
/// What grows in a styled tank, from the middle of the case and back from its
/// front as for the fish. The kelp stands behind the blue pane. A house with
/// few objects goes without the last three.
const GROWTH: [Coral; 8] = [
    Coral {
        at: [-0.399, 0.512],
        high: 0.349,
        ..CORALS[0]
    },
    Coral {
        at: [-0.050, 0.547],
        high: 0.321,
        ..CORALS[1]
    },
    Coral {
        at: [-0.212, 0.554],
        high: 0.187,
        ..CORALS[2]
    },
    Coral {
        name: "veg_coral_seaplume_01",
        min: [-0.8560, -0.7305, -0.0620],
        max: [0.7964, 0.7837, 1.1562],
        at: [0.210, 0.554],
        high: 0.273,
    },
    KELP,
    Coral {
        name: SPONGE,
        min: SPONGE_BOX[0],
        max: SPONGE_BOX[1],
        at: [0.404, 0.505],
        high: 0.231,
    },
    Coral {
        at: [-0.009, 0.882],
        high: 0.504,
        ..KELP
    },
    Coral {
        at: [0.004, 0.345],
        high: 0.133,
        ..CORALS[2]
    },
];
const KELP: Coral = Coral {
    name: "veg_ocean_kelp_sml_01",
    min: [-0.3843, -0.4268, -0.3364],
    max: [0.3491, 0.3818, 1.9497],
    at: [0.413, 0.882],
    high: 0.651,
};
// Underside of the sheet behind the water, from the wall line. It clears
// the 150 mm wall lining, and the pile hides the rear pane of the case.
const SHEET_BACK: f32 = 0.160;
// Loaded partitions. Laid flat they carry the visitor's collision under
// the glass, with every edge behind the polished front.
const DECK_LENGTH: f32 = 3.594;
const DECK_HALF_THICK: f32 = 0.10998995;
const DECK_END: f32 = 0.15;

/// Extra has no scale of its own. The wall tank fits its scale to the room,
/// so carry it in whole turns, one for each hundredth.
pub(super) fn sized(scale: f32, pitch: f32) -> f32 {
    (scale * 100.).round() * 360. + pitch
}

/// Heading of the case against the display. LARP_MANSION_TANK=turned puts
/// the other long pane in front, to compare the two in the game.
fn case_yaw(setting: Option<&str>) -> f32 {
    if setting == Some("turned") { 180. } else { 0. }
}

pub(super) fn decorative_scale(model: u64, tilt: f32) -> Option<f32> {
    let turns = (tilt / 360.).floor();
    let scaled = [TANK, FISH, ORNAMENTS, TANG, PERMIT, MAHI, MACKEREL, SPONGE].into_iter();
    let mut scaled = scaled.chain(CORALS.iter().map(|c| c.name));
    if turns >= 2. && scaled.any(|m| model == mm3(m)) {
        Some(turns / 100.)
    } else if model == mm3(projector::MODEL) {
        Some(projector::SCALE)
    } else if model == mm3(TANK) {
        Some(TANK_SCALE)
    } else if model == mm3(FISH) {
        Some(FISH_SCALE)
    } else if model == mm3(ORNAMENTS) {
        Some(HOOK_SCALE)
    } else {
        None
    }
}

// Highest point of the staggered floor finish. No terrain snapping upstairs.
pub(super) const SURFACE: f32 = 0.018;

#[derive(Clone, Copy, Debug)]
pub(super) struct Piece {
    pub level: usize,
    pub name: &'static str,
    pub prop: Extra,
}

impl Piece {
    pub fn within(&self, floor: Rect) -> bool {
        (0..2).all(|i| {
            let v = self.prop.at[i] - super::ORIGIN[i];
            floor.min[i] <= v && v <= floor.max[i]
        })
    }
}

fn extent(p: Placement) -> Rect {
    if p.kind == SCREEN {
        let [a, b] = [projector::MIN, projector::MAX].map(|[x, y, _]| {
            let q = turned(p, SCREEN, x * projector::SCALE, y * projector::SCALE, 0.);
            [q.x, q.y]
        });
        return Rect::between(a, b);
    }
    let [a, b, c, d] = catalog::footprint(p);
    Rect::between(a, c).union(Rect::between(b, d))
}

fn contains(outer: Rect, inner: Rect, gap: f32) -> bool {
    (0..2).all(|i| outer.min[i] + gap <= inner.min[i] && inner.max[i] <= outer.max[i] - gap)
}

fn intersects(a: Rect, b: Rect) -> bool {
    (0..2).all(|i| a.min[i] < b.max[i] && b.min[i] < a.max[i])
}

fn blocks_door(area: Rect, door: &super::super::mansionplan::Door) -> bool {
    intersects(area, reef::approach(door))
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub(in super::super) enum FitIssue {
    Door(Entrance),
    Space,
}

// Check every opening first, including ones a neighbouring room owns.
fn blocking_door(plan: &Plan, layout: &[Placement]) -> Option<Entrance> {
    for &item in layout {
        let area = extent(item);
        if let Some(d) = plan.doors.iter().find(|d| blocks_door(area, d)) {
            return Some(d.entrance);
        }
    }
    None
}

// The model on the desk still stands its samples in the places of these sets.
// Share one set of physical wall panels across all the rooms in this drawing
// revision.
pub(in super::super) fn sample_checker(plan: &Plan) -> impl Fn(&Room) -> Option<FitIssue> + '_ {
    let panels = std::cell::OnceCell::new();
    move |room| {
        if reef::display(plan, room).is_some() {
            return None;
        }
        let set = arrangement(plan, room)?;
        if let Some(door) = blocking_door(plan, &set) {
            return Some(FitIssue::Door(door));
        }
        if !matches!(
            room.spec.kind,
            RoomKind::Cinema | RoomKind::Aquarium | RoomKind::Dining | RoomKind::Library
        ) {
            return None;
        }
        // A wall construction error belongs to the plan as a whole.
        let walls = panels.get_or_init(|| walls::panels(plan).ok()).as_deref()?;
        (!has_space(walls, room, &set)).then_some(FitIssue::Space)
    }
}

#[cfg(test)]
pub(in super::super) fn fit_issue(plan: &Plan, room: &Room) -> Option<FitIssue> {
    sample_checker(plan)(room)
}

#[cfg(test)]
pub(in super::super) fn obstructed_by(plan: &Plan, room: &Room) -> Option<Entrance> {
    match fit_issue(plan, room) {
        Some(FitIssue::Door(door)) => Some(door),
        _ => None,
    }
}

// Short wall returns can extend into the room at narrow piers.
fn has_space(panels: &[walls::Panel], room: &Room, layout: &[Placement]) -> bool {
    layout.iter().enumerate().all(|(i, &item)| {
        let area = extent(item);
        // This 3.602 m stand has 199 mm clearance in the 4 m prefab.
        let margin = if item.kind == YACHT_TABLE { 0.19 } else { 0.20 };
        contains(room.floor, area, margin)
            && !panels.iter().any(|wall| intersects(area, wall.footprint()))
            // All preset pieces are quarter-turned. Keep the same 40 mm gap
            // around wall fittings as around free-standing catalogue pieces.
            && !layout[..i].iter().any(|&p| {
                let other = extent(p);
                (0..2).all(|j| area.min[j] < other.max[j] + 0.04 && other.min[j] < area.max[j] + 0.04)
            })
    })
}

fn clear(plan: &Plan, panels: &[walls::Panel], room: &Room, layout: &[Placement]) -> bool {
    blocking_door(plan, layout).is_none() && has_space(panels, room, layout)
}

fn turned(p: Placement, kind: u16, x: f32, y: f32, yaw: f32) -> Placement {
    let (s, c) = p.heading.to_radians().sin_cos();
    Placement {
        kind,
        x: p.x + c * x - s * y,
        y: p.y + s * x + c * y,
        heading: (p.heading + yaw).rem_euclid(360.),
    }
}

impl Room {
    // The ivory Plaza seat, measured from the wall opposite the door.
    // The desk, full-size chair and reading light share the same pivot.
    pub(in super::super) const READING_SEAT: u16 = 388;
    pub(in super::super) const READING_INSET: f32 = 1.65;

    /// Desk and chair pivots and finished heights in the doorway frame.
    /// Leave the chair and keyboard left of the pedestal drawers. The
    /// measured chair base clears the desk by 54 mm.
    pub(in super::super) fn study_set(&self, normal: usize) -> Option<[[f32; 3]; 2]> {
        let size: [f32; 2] = std::array::from_fn(|i| self.floor.max[i] - self.floor.min[i]);
        if self.spec.kind != RoomKind::Study || !size.iter().all(|&s| s >= 4.) {
            return None;
        }
        let rear = *size.get(normal)? * 0.5;
        Some([
            [0.18, rear - 0.64, catalog::height(DESK)],
            [0., rear - 1.57, catalog::height(STUDY_CHAIR)],
        ])
    }
}

fn arrangement(plan: &Plan, room: &Room) -> Option<Vec<Placement>> {
    let inward @ (axis, _) = room.inward(plan)?;
    let [x, y] = room.floor.center();
    let origin = Placement {
        kind: 0,
        x,
        y,
        heading: room_heading(inward),
    };
    let size = |i: usize| room.floor.max[i] - room.floor.min[i];
    let (depth, width) = (size(axis), size(1 - axis));
    let rear = depth * 0.5;
    let mut set = Vec::new();
    match room.spec.kind {
        RoomKind::Living => {
            let [seat, table] = room.living_set()?;
            set.push(turned(origin, LOVESEAT, seat[0], seat[1], -90.));
            set.push(turned(origin, COFFEE_TABLE, table[0], table[1], -90.));
        }
        RoomKind::Bedroom => {
            // The bed origin is at the headboard. The drawers on the
            // matching side tables face the same way as the bed's foot.
            let [bed, left, right] = room.bedroom_set(axis)?;
            set.push(turned(origin, QUEEN_BED, bed[0], bed[1], 0.));
            for [u, v] in [left, right] {
                set.push(turned(origin, NIGHTSTAND, u, v, 0.));
            }
        }
        RoomKind::Kitchen => {
            // All three fronts face local -Y.
            let run = room.kitchen_set(axis)?;
            for (kind, [u, v]) in [REFRIGERATOR, STEEL_SINK, RANGE].into_iter().zip(run) {
                set.push(turned(origin, kind, u, v, 0.));
            }
        }
        RoomKind::Study => {
            let [desk, chair] = room.study_set(axis)?;
            set.push(turned(origin, DESK, desk[0], desk[1], 0.));
            set.push(turned(origin, STUDY_CHAIR, chair[0], chair[1], 180.));
        }
        RoomKind::Cinema => {
            // The pivot is off-centre near the top of its case.
            set.push(turned(
                origin,
                SCREEN,
                projector::X,
                rear - projector::INSET,
                0.,
            ));
            for side in [-1., 1.] {
                set.push(turned(origin, SPEAKER, side * 1.78, rear - 0.64, 0.));
            }
            // Keep the two rows together when a room is stretched.
            let run = depth.min(8.);
            for distance in [run * 0.375, run * 0.60] {
                set.push(turned(origin, SOFA, 0., rear - distance, 180.));
            }
        }
        RoomKind::Library => {
            for side in [-1., 1.] {
                for distance in [2.90, 1.84] {
                    set.push(turned(
                        origin,
                        SHELF,
                        side * (width * 0.5 - 0.33),
                        rear - distance,
                        -side * 90.,
                    ));
                }
            }
            set.push(turned(
                origin,
                Room::READING_SEAT,
                0.,
                rear - Room::READING_INSET,
                0.,
            ));
        }
        RoomKind::Aquarium => {
            set.push(turned(origin, YACHT_TABLE, 0., rear - 0.96, 0.));
        }
        RoomKind::Dining => {
            // Leave the entrance clear and the Lagoon arms 64 mm from
            // the Cove top. Turn the whole arrangement in deeper rooms.
            let table = turned(
                origin,
                TABLE,
                0.,
                0.15,
                if depth > width { 90. } else { 0. },
            );
            set.push(table);
            for x in [-0.78, 0.78] {
                set.push(turned(table, CHAIR, x, 0.91, 0.));
                set.push(turned(table, CHAIR, x, -0.91, 180.));
            }
        }
        _ => return None,
    }
    Some(set)
}

// The complete case, its hidden supports and its contents. Reserve them as
// one set, so a crowded house never keeps an empty or floating tank.
fn wall_tank(d: &reef::Display, level: usize) -> Vec<Piece> {
    let mut out = Vec::new();
    let mut add = |name, across, from_wall, z, yaw: f32, tilt| {
        let [x, y] = d.point(across, from_wall);
        out.push(Piece {
            level,
            name,
            prop: Extra {
                model: mm3(name),
                at: world([x, y, level as f32 * WALL_HEIGHT + SURFACE + z]),
                heading: (d.heading + yaw).rem_euclid(360.),
                tilt,
                nosnap: true,
                ..Extra::PLAIN
            },
        });
    };
    let tank = d.tank;
    let [case, depth, height] = tank.size();
    // The 3 m panel would reach through the wall behind a shallow tank.
    let edge = tank.front() + 0.01;
    let (deck, half) = if edge >= 2.95 {
        ("prefab_am_wall_partition_02a", 1.5)
    } else {
        ("prop_am_wall_partition_01a", 0.75)
    };
    let end = d.width * 0.5 - DECK_END;
    let count = (2. * end / DECK_LENGTH).ceil().max(2.) as usize;
    for i in 0..count {
        // Overlap the runs from both ends, 4 mm apart in height.
        let last = i + 1 == count;
        let across = if last {
            end
        } else {
            i as f32 * DECK_LENGTH - end
        };
        let z = tank.base - 0.01 - DECK_HALF_THICK - (i % 2) as f32 * 0.004;
        let yaw = if last { -90. } else { 90. };
        add(deck, across, edge - half, z, yaw, 90.);
    }
    let case_yaw = case_yaw(super::super::switch("LARP_MANSION_TANK").as_deref());
    for i in 0..tank.count {
        let across = tank.center(i).unwrap_or(0.);
        add(
            TANK,
            across,
            tank.inset,
            tank.base,
            case_yaw,
            sized(tank.scale, 0.),
        );
        for (j, (name, [u, back, size, up, yaw])) in SHOAL.into_iter().enumerate() {
            // Two cases share the fish.
            if j % tank.count != i {
                continue;
            }
            let (across, out) = (across + u * case, tank.front() - back * depth);
            let (k, z) = if name == FISH {
                (size * height, tank.base + up * height)
            } else {
                let k = size * height / ORNAMENTS_HIGH;
                (k, tank.rim() - ORNAMENTS_MAX[2] * k)
            };
            let k = (k * 100.).round() / 100.;
            add(name, across, out, z, yaw, sized(k, 0.));
        }
        for (j, c) in CORALS.iter().enumerate() {
            if j % tank.count != i {
                continue;
            }
            let k = (c.high * height / (c.max[2] - c.min[2]) * 100.).round() / 100.;
            // The box is not about the pivot.
            let [x, y] = [0, 1].map(|a| (c.min[a] + c.max[a]) * 0.5 * k);
            let across = tank.center(i).unwrap_or(0.) + c.at[0] * case - x;
            let out = tank.front() - c.at[1] * depth + y;
            add(
                c.name,
                across,
                out,
                tank.base + REEF * height,
                0.,
                sized(k, 0.),
            );
        }
    }
    let first = out.iter().position(|p| p.name == TANK).unwrap_or(0);
    for i in 0..tank.count {
        // Two cases share a lap behind the joint.
        let prop = refit::backdrop(
            d.point(tank.center(i).unwrap_or(0.), SHEET_BACK - i as f32 * 0.002),
            d.heading,
            case,
            level as f32 * WALL_HEIGHT,
            SURFACE + tank.rim(),
        );
        // Keep each sheet next to the case it backs.
        let at = out[first..]
            .iter()
            .enumerate()
            .filter(|(_, p)| p.name == TANK)
            .nth(i)
            .map_or(out.len(), |(j, _)| first + j + 1);
        let parts = [(refit::WEAVE, prop), (sheet::WALNUT, lid(d, i, level))];
        let parts = parts.map(|(name, prop)| Piece { level, name, prop });
        out.splice(at..at, parts);
    }
    out
}

/// One leaf of walnut on the rim of a case. The back of the screen which hung
/// here came out through the roof (HomeScout 20261222-051624-099).
fn lid(d: &reef::Display, i: usize, level: usize) -> Extra {
    let [broad, long] = Stone::Walnut.size();
    let k = (d.tank.size()[0] / long * 100.).ceil() / 100.;
    let out = d.tank.front() + 0.045 - broad * k * 0.5;
    let [x, y] = d.point(d.tank.center(i).unwrap_or(0.), out);
    let z = level as f32 * WALL_HEIGHT + SURFACE + d.tank.rim() + 0.008;
    let along_x = d.heading.rem_euclid(180.) == 0.;
    sheet::leaf(Stone::Walnut, [x, y, z], sheet::Look::Down, along_x, k)
}

/// The wall tank of a styled room. The case with its glass stays away: its
/// dirt let the mirrored garden through in bright flecks and was gray
/// everywhere else, whatever the light (HomeScout 20261221-224230-517 to
/// 20261222-061904-650). Corals and fish on marble stand behind a clean pane in
/// a dark frame, between the walls and the ceiling of the room, and a blue pane
/// closes the water behind them. So the canopy and
/// the panels which carried the case go as well. The case never stopped a
/// player either. Fish without threads replace the marlin and the mobiles.
/// Where the house has no objects for the `whole` tank, the last three plants
/// and the last fish stay away. `stone` is that of the walls, and `ends` how
/// thick it is at both ends of the tank. The ceiling is `high` over the deck.
pub(super) fn quiet_tank(
    set: &mut Vec<Piece>,
    d: &reef::Display,
    (level, high): (usize, f32),
    whole: bool,
    (stone, ends): (Stone, [f32; 2]),
) {
    let less = |n: usize| if whole { 0 } else { n };
    set.clear();
    let [case, depth, height] = d.tank.size();
    let floor = level as f32 * WALL_HEIGHT;
    let bed = SURFACE + d.tank.base + refit::BED_TOP;
    let sheets = [
        (refit::BED, refit::bed(d, floor)),
        (refit::WATER.model(), refit::water_back(d, [floor, high])),
        (refit::DEEP, refit::deep(d, [floor, high]).into_iter().collect()),
    ];
    let sheets = sheets.into_iter();
    let sheets = sheets.flat_map(|(name, all)| all.into_iter().map(move |prop| (name, prop)));
    let front = refit::front(d, [floor, high], stone, ends);
    let front = front.into_iter().map(|prop| {
        let mut of = Stone::ALL.into_iter().map(Stone::model);
        let name = of.find(|n| prop.model == mm3(n));
        (name.unwrap_or(refit::FRONT), prop)
    });
    set.extend(
        sheets
            .chain(front)
            .map(|(name, prop)| Piece { level, name, prop }),
    );
    let middle = |j: usize| d.tank.center(j % d.tank.count).unwrap_or(0.);
    for (j, c) in GROWTH.iter().enumerate().take(GROWTH.len() - less(3)) {
        let k = (c.high * height / (c.max[2] - c.min[2]) * 100.).round() / 100.;
        let [x, y] = [0, 1].map(|a| (c.min[a] + c.max[a]) * 0.5 * k);
        let [x, y] = d.point(
            middle(j) + c.at[0] * case - x,
            d.tank.front() - c.at[1] * depth + y,
        );
        set.push(Piece {
            level,
            name: c.name,
            prop: Extra {
                model: mm3(c.name),
                at: world([x, y, floor + bed]),
                heading: d.heading,
                nosnap: true,
                scale: k,
                collision: false,
                ..Extra::PLAIN
            },
        });
    }
    for (j, (name, [u, back, up, k, yaw])) in
        LOOSE.into_iter().enumerate().take(LOOSE.len() - less(1))
    {
        let [x, y] = d.point(middle(j) + u * case, d.tank.front() - back * depth);
        let z = floor + SURFACE + d.tank.base + up * height;
        set.push(Piece {
            level,
            name,
            prop: Extra {
                model: mm3(name),
                at: world([x, y, z]),
                heading: (d.heading + yaw).rem_euclid(360.),
                tilt: sized((k * d.tank.scale * 10.).round() / 100., 0.),
                nosnap: true,
                ..Extra::PLAIN
            },
        });
    }
}

/// The tank on its table in a styled room. The small case shows patches at
/// 3.25 times its size and the threads of the mobiles
/// (HomeScout 20261222-091535-477), so a longer case takes its place, and loose
/// fish and a coral take those of the marlin and the mobiles. The sideboard
/// stands under the middle of the case, where the table was.
pub(super) fn quiet_table(set: &mut [Piece]) {
    let Some(case) = set.iter_mut().find(|p| p.name == TANK) else {
        return;
    };
    case.name = CASE;
    case.prop.model = mm3(CASE);
    case.prop.at[2] += STAND_TOP - TABLE_TOP;
    let at = case.prop;
    let (s, c) = at.heading.to_radians().sin_cos();
    if let Some(table) = set
        .iter_mut()
        .find(|p| p.name == sets::YACHT_DINING_TABLE.name)
    {
        let [x, y] = [0, 1].map(|i| (STAND.min[i] + STAND.max[i]) * -0.5 * STAND_SCALE);
        table.name = STAND.name;
        table.prop.model = mm3(STAND.name);
        table.prop.at[0] = at.at[0] + c * x - s * y;
        table.prop.at[1] = at.at[1] + s * x + c * y;
        table.prop.scale = STAND_SCALE;
    }
    let swims = set
        .iter_mut()
        .filter(|p| [FISH, ORNAMENTS].contains(&p.name));
    for (p, (name, [x, y, z, k, yaw])) in swims.zip(FEW) {
        p.name = name;
        p.prop.model = mm3(name);
        p.prop.at = [
            at.at[0] + c * x - s * y,
            at.at[1] + s * x + c * y,
            at.at[2] + z,
        ];
        p.prop.heading = (at.heading + yaw).rem_euclid(360.);
        p.prop.tilt = sized(k, 0.);
    }
}

/// Place and heading of the case on the table of a styled room.
pub(super) fn small_tank(p: &Piece) -> Option<([f32; 3], f32)> {
    (p.name == CASE).then_some((p.prop.at, p.prop.heading))
}

/// Whether the case or the marble bed of this tank is in the set.
pub(super) fn has_wall_tank(set: &[Piece], level: usize, d: &reef::Display) -> bool {
    let floor = level as f32 * WALL_HEIGHT;
    let [x, y] = d.point(d.tank.center(0).unwrap_or(0.), d.tank.inset);
    let at = world([x, y, floor + SURFACE + d.tank.base]);
    let bed = refit::bed(d, floor)[0].at;
    let own = |p: &Piece| match p.name {
        TANK => p.prop.at == at,
        refit::BED => p.prop.at == bed,
        _ => false,
    };
    set.iter().any(own)
}

/// The largest wall tank up to `size`, or None for the one on its table. A
/// room without the space for the table keeps the smallest wall tank.
pub(super) fn fitted_tank(
    plan: &Plan,
    room: &Room,
    panels: &[walls::Panel],
    size: reef::Size,
) -> Option<reef::Display> {
    let full = reef::display_within(plan, room, panels)?;
    let one = || {
        reef::one_case(plan, room, panels)
            .filter(|d| d.width == full.width || refit::curtains(d, 0.).is_some())
    };
    let table = || arrangement(plan, room).is_some_and(|set| clear(plan, panels, room, &set));
    match size {
        reef::Size::Full => Some(full),
        reef::Size::One => one().or_else(|| (!table()).then_some(full)),
        reef::Size::Table => (!table()).then(|| one().unwrap_or(full)),
    }
}

/// The set of a room with its largest aquarium.
pub(super) fn room_set(
    plan: &Plan,
    room: &Room,
    panels: &[walls::Panel],
    level: usize,
) -> Option<Vec<Piece>> {
    let tank = reef::display_within(plan, room, panels);
    sized_set(plan, room, panels, level, tank)
}

pub(super) fn sized_set(
    plan: &Plan,
    room: &Room,
    panels: &[walls::Panel],
    level: usize,
    tank: Option<reef::Display>,
) -> Option<Vec<Piece>> {
    if let Some(d) = tank {
        return Some(wall_tank(&d, level));
    }
    let set = arrangement(plan, room)?;
    if !clear(plan, panels, room, &set) {
        return None;
    }
    let mut result = Vec::new();
    let piece = |name: &'static str, x, y, z, heading| Piece {
        level,
        name,
        prop: Extra {
            model: mm3(name),
            at: world([x, y, level as f32 * WALL_HEIGHT + SURFACE + z]),
            heading,
            tilt: 0.,
            nosnap: true,
            ..Extra::PLAIN
        },
    };
    let add =
        |result: &mut Vec<Piece>, p: Placement, surface: f32| {
            result.extend(catalog::pieces(&[p]).into_iter().map(
                |(name, [x, y, lift], heading)| {
                    // The sink's catalogue bounds extend 321 mm below its
                    // visible feet. On a level slab the feet sit at the pivot.
                    let z = if p.kind == STEEL_SINK { 0. } else { lift };
                    piece(name, x, y, surface + z, heading)
                },
            ));
        };
    for p in set {
        if p.kind == SCREEN {
            result.push(piece(
                projector::MODEL,
                p.x,
                p.y,
                projector::LIFT,
                p.heading,
            ));
            continue;
        }
        add(&mut result, p, 0.);
        let detail = |name, x, y, z, yaw| {
            let at = turned(p, p.kind, x, y, yaw);
            piece(name, at.x, at.y, z, at.heading)
        };
        if p.kind == SHELF {
            // The loaded shelf top is 905.273 mm above the rear pivot.
            // Centre the measured book set on it, including its own lift.
            let books = turned(p, BOOKS, -0.004, -0.194, 0.);
            if !contains(extent(p), extent(books), 0.05) {
                return None;
            }
            add(&mut result, books, 0.905273);
            // The lower boards have less headroom. Fit two shorter groups
            // on the bottom board and a continuous row on the middle one.
            result.push(detail("prop_am_books_01a", -0.008, -0.194, 0.457033, 0.));
            result.push(detail("prop_am_books_03a", -0.195, -0.205, 0.019488, 0.));
            result.push(detail("prop_am_books_05a", 0.245, -0.190, 0.019, 0.));
        } else if p.kind == DESK {
            // The pivot is below the centre of the worktop. Keep the
            // lamp on the drawers and turn the shade towards the keys.
            let lamp = turned(p, TASK_LAMP, 0.56, 0.11, 180.);
            let laptop = turned(p, LAPTOP, -0.18, -0.04, 0.);
            if catalog::overlaps(lamp, laptop)
                || [lamp, laptop].into_iter().any(|item| {
                    !contains(extent(p), extent(item), 0.05)
                        || SURFACE + catalog::height(DESK) + catalog::height(item.kind)
                            >= WALL_HEIGHT
                })
            {
                return None;
            }
            for item in [lamp, laptop] {
                add(&mut result, item, catalog::height(DESK));
            }
        } else if p.kind == YACHT_TABLE {
            // The entire static display sits inside the stand's footprint.
            result.push(detail(TANK, 0., 0., TABLE_TOP, 0.));
            for [x, y, z, yaw] in SCHOOL {
                result.push(detail(FISH, x, y, z, yaw));
            }
            for [x, y, z, yaw] in HOOKS {
                result.push(detail(ORNAMENTS, x, y, z, yaw));
            }
        }
    }
    Some(result)
}

// Dress only complete dining sets, after the shell and all seats have been
// allocated. The Cove's pivot sits on the finished floor. Work relative to
// it so the same low bowl stays centred upstairs and on a rotated table.
pub(super) fn centerpiece(set: &[Piece]) -> Option<Piece> {
    let table = set.first()?;
    if set.len() != 5 || catalog::kind_of(table.prop.model) != Some(TABLE) {
        return None;
    }
    let origin = Placement {
        kind: TABLE,
        x: 0.,
        y: 0.,
        heading: table.prop.heading,
    };
    let bowl = turned(origin, SHELL_BOWL, -0.00000328, 0.00329825, 0.);
    if !contains(extent(origin), extent(bowl), 0.05) {
        return None;
    }
    let contents = catalog::pieces(&[bowl]);
    let &[(name, [dx, dy, lift], heading)] = contents.as_slice() else {
        return None;
    };
    let [x, y, z] = table.prop.at;
    Some(Piece {
        level: table.level,
        name,
        prop: Extra {
            model: mm3(name),
            at: [x + dx, y + dy, z + catalog::height(TABLE) + lift],
            heading,
            tilt: 0.,
            nosnap: true,
            ..Extra::PLAIN
        },
    })
}

#[cfg(test)]
mod tests {
    use super::super::super::mansionplan::{
        Design, RoomDoor,
        edit::{Edge, Layout},
    };
    use super::*;

    fn layout(kind: RoomKind, edge: Edge, width: f32, depth: f32) -> Layout {
        let d = Design::default();
        let mut l = Layout::blank(28, 18, d.garage);
        let mut r = Layout::from_design(&d).unwrap().rooms[0];
        r.room.spec.kind = kind;
        r.room.spec.door = match kind {
            RoomKind::Kitchen => RoomDoor::Open,
            RoomKind::Living if width >= 5. => RoomDoor::Open,
            RoomKind::Library
            | RoomKind::Aquarium
            | RoomKind::Living
            | RoomKind::Bedroom
            | RoomKind::Study => RoomDoor::Single,
            _ => RoomDoor::Double,
        };
        r.room.floor = Rect::between([-4., 4.], [-4. + width, 4. + depth]);
        r.door_edge = edge;
        r.offset_m = 0.;
        l.rooms.push(r);
        l
    }

    #[test]
    fn full_size_presets_face_the_entrance_and_fit_after_turning_or_moving() {
        for (kind, width, depth, count) in [
            (RoomKind::Living, 7., 6., 2),
            (RoomKind::Living, 4., 4., 2),
            (RoomKind::Bedroom, 6., 5., 3),
            (RoomKind::Kitchen, 5., 4., 3),
            (RoomKind::Study, 5., 4., 4),
            (RoomKind::Cinema, 8., 6., 5),
            (RoomKind::Library, 6., 5., 21),
            (RoomKind::Aquarium, 6., 4., 5),
            (RoomKind::Dining, 6., 5., 5),
        ] {
            for edge in [Edge::Front, Edge::Left, Edge::Rear, Edge::Right] {
                let mut draft = layout(kind, edge, width, depth);
                for i in 0..2 {
                    if i == 1 {
                        draft.rooms[0].room.floor =
                            Rect::between([1., 5.], [1. + depth, 5. + width]);
                        if draft.rooms[0].room.spec.door != RoomDoor::Open {
                            draft.rooms[0].offset_m = 0.5;
                        }
                    }
                    let plan = draft.plan().unwrap();
                    let r = &plan.rooms[0];
                    let walls = walls::panels(&plan).unwrap();
                    let parts = room_set(&plan, r, &walls, i)
                        .unwrap_or_else(|| panic!("{kind:?} {edge:?} {i}"));
                    assert_eq!(parts.len(), count);
                    for p in &parts {
                        assert_eq!(p.level, i);
                        assert_eq!(p.prop.model, mm3(p.name));
                        assert!(p.prop.nosnap && p.prop.tilt == 0.);
                        let z = p.prop.at[2] - super::super::ORIGIN[2] - i as f32 * WALL_HEIGHT;
                        if p.name == projector::MODEL {
                            assert!((z - 2.488).abs() < 0.001);
                        } else {
                            assert!((0.017..2.50).contains(&z));
                        }
                    }
                    if kind == RoomKind::Living {
                        let yaw = (room_heading(r.inward(&plan).unwrap()) - 90.).rem_euclid(360.);
                        assert_eq!(parts[0].name, "prop_am_sofa_18a_2s");
                        assert_eq!(parts[1].name, "prop_am_table_coffee_ky35_01a");
                        assert!(parts.iter().all(|p| p.prop.heading == yaw));
                    }
                    if kind == RoomKind::Bedroom || kind == RoomKind::Kitchen {
                        let inward = r.inward(&plan).unwrap();
                        let [x, y] = r.floor.center();
                        let yaw = room_heading(inward).rem_euclid(360.);
                        let (s, c) = yaw.to_radians().sin_cos();
                        let (anchors, expected) = if kind == RoomKind::Kitchen {
                            (
                                r.kitchen_set(inward.0).unwrap(),
                                [
                                    ("prop_am_fridge_01a", 0.),
                                    ("mint_sink_steel_01a", 0.),
                                    ("prop_am_cooker_01a", 0.),
                                ],
                            )
                        } else {
                            (
                                r.bedroom_set(inward.0).unwrap(),
                                [
                                    ("prop_am_bed_queen_04a", 0.),
                                    ("prop_am_table_side_14a", 0.00000899937),
                                    ("prop_am_table_side_14a", 0.00000899937),
                                ],
                            )
                        };
                        for ((piece, [u, v]), (name, lift)) in
                            parts.iter().zip(anchors).zip(expected)
                        {
                            let target = world([
                                x + c * u - s * v,
                                y + s * u + c * v,
                                i as f32 * WALL_HEIGHT + SURFACE + lift,
                            ]);
                            assert_eq!(piece.name, name);
                            assert_eq!(piece.prop.heading, yaw);
                            assert!((0..3).all(|k| (piece.prop.at[k] - target[k]).abs() < 0.001));
                        }
                    }
                    if kind == RoomKind::Cinema {
                        let facing = room_heading(r.inward(&plan).unwrap()).rem_euclid(360.);
                        assert_eq!(parts[0].prop.heading, facing);
                        assert_eq!(parts[0].name, projector::MODEL);
                        let axis = r.inward(&plan).unwrap().0;
                        let across = 1 - axis;
                        let set = arrangement(&plan, r).unwrap();
                        let screen = extent(set[0]);
                        let centre = r.floor.center()[across];
                        assert!((screen.center()[across] - centre).abs() < 0.0001);
                        for p in &set[1..3] {
                            let speaker = extent(*p);
                            let side = speaker.center()[across] - centre;
                            assert!((side.abs() - 1.78).abs() < 0.0001);
                            let gap = if side < 0. {
                                screen.min[across] - speaker.max[across]
                            } else {
                                speaker.min[across] - screen.max[across]
                            };
                            assert!((0.189..0.191).contains(&gap));
                        }
                        assert_eq!(parts.last().unwrap().prop.heading, (facing + 180.) % 360.);
                    }
                    if kind == RoomKind::Study {
                        let (axis, sign) = r.inward(&plan).unwrap();
                        let yaw = room_heading((axis, sign)).rem_euclid(360.);
                        let (s, c) = yaw.to_radians().sin_cos();
                        let [x, y] = r.floor.center();
                        let rear = (r.floor.max[axis] - r.floor.min[axis]) * 0.5;
                        let positions = [
                            ("prop_am_desk_cheap_02a", 0.18, 0.64, 0.000006, 0.),
                            ("prop_am_light_table_task_02a", 0.74, 0.53, 0.750049, 180.),
                            ("prop_am_laptop_02a", 0., 0.68, 0.750537, 0.),
                            ("prop_am_chair_office_03a", 0., 1.57, 0.006572, 180.),
                        ];
                        for (piece, (name, u, v, z, turn)) in parts.iter().zip(positions) {
                            let expected = world([
                                x + c * u - s * (rear - v),
                                y + s * u + c * (rear - v),
                                i as f32 * WALL_HEIGHT + SURFACE + z,
                            ]);
                            assert_eq!(piece.name, name);
                            assert_eq!(piece.prop.heading, (yaw + turn) % 360.);
                            assert!((0..3).all(|j| (piece.prop.at[j] - expected[j]).abs() < 0.001));
                        }
                    }
                    if kind == RoomKind::Library {
                        let chair = parts.last().unwrap();
                        let (axis, sign) = r.inward(&plan).unwrap();
                        let rear = if sign > 0. { r.floor.max } else { r.floor.min };
                        let mut at = r.floor.center();
                        at[axis] = rear[axis] - sign * 1.65;
                        let z = i as f32 * WALL_HEIGHT + SURFACE + 0.00005492568;
                        assert_eq!(chair.name, "prop_am_sofa_11a_1s");
                        assert_eq!(chair.prop.at, world([at[0], at[1], z]));
                        for shelf in parts.chunks_exact(5) {
                            assert_eq!(shelf[1].name, "prop_am_books_cars_01a");
                            for (books, z) in
                                shelf[1..].iter().zip([0.90627, 0.457033, 0.019488, 0.019])
                            {
                                assert_eq!(books.prop.heading, shelf[0].prop.heading);
                                assert!((books.prop.at[2] - shelf[0].prop.at[2] - z).abs() < 0.001);
                            }
                        }
                    }
                    if kind == RoomKind::Aquarium {
                        assert_eq!(parts[0].name, "mint_yacht_dining_table_01a");
                        assert_eq!(parts[1].name, TANK);
                        let fish = [FISH, ORNAMENTS, ORNAMENTS];
                        assert!(parts[2..].iter().map(|f| f.name).eq(fish));
                    }
                }
            }
        }
    }

    #[test]
    fn dining_set_keeps_the_bowl_supported_and_all_lagoon_seats_clear() {
        for edge in [Edge::Front, Edge::Left, Edge::Rear, Edge::Right] {
            for (width, depth) in [(6., 5.), (5., 6.)] {
                let plan = layout(RoomKind::Dining, edge, width, depth).plan().unwrap();
                let room = &plan.rooms[0];
                let panels = walls::panels(&plan).unwrap();
                let required = room_set(&plan, room, &panels, 1).unwrap();
                assert_eq!(required.len(), 5);
                assert!(centerpiece(&required[..4]).is_none());
                let table = required[0];
                assert_eq!(table.name, "prop_am_table_dining_08a");
                let inward = room.inward(&plan).unwrap();
                let deep = if inward.0 == 0 {
                    width > depth
                } else {
                    depth > width
                };
                let turn = if deep { 90. } else { 0. };
                assert_eq!(
                    table.prop.heading,
                    (room_heading(inward) + turn).rem_euclid(360.)
                );
                let placement = |piece: Piece, kind| Placement {
                    kind,
                    x: piece.prop.at[0] - table.prop.at[0],
                    y: piece.prop.at[1] - table.prop.at[1],
                    heading: piece.prop.heading,
                };
                let top = placement(table, TABLE);
                for (chair, [x, y, yaw]) in required[1..].iter().zip([
                    [-0.78, 0.91, 0.],
                    [-0.78, -0.91, 180.],
                    [0.78, 0.91, 0.],
                    [0.78, -0.91, 180.],
                ]) {
                    assert_eq!(chair.name, "prop_am_chair_arm_11a");
                    let actual = placement(*chair, CHAIR);
                    let expected = turned(top, CHAIR, x, y, yaw);
                    assert_eq!(actual.heading, expected.heading);
                    assert!(
                        (actual.x - expected.x).abs() < 0.001
                            && (actual.y - expected.y).abs() < 0.001
                    );
                    assert!((chair.prop.at[2] - table.prop.at[2] - 0.0011731386).abs() < 0.00002);
                }
                let bowl = centerpiece(&required).unwrap();
                assert_eq!(bowl.name, "prop_am_decor_bowl_shells_01a");
                assert!(bowl.prop.nosnap && bowl.level == 1);
                assert_eq!(bowl.prop.heading, table.prop.heading);
                let base = extent(placement(bowl, SHELL_BOWL));
                assert!(contains(extent(top), base, 0.05));
                assert!(base.center().iter().all(|v| v.abs() < 0.0005));
                assert!((bowl.prop.at[2] - table.prop.at[2] - 0.753017813).abs() < 0.00002);
            }
        }
    }

    #[test]
    fn minimum_library_width_keeps_the_plaza_seat_clear_of_both_shelves() {
        let plan = layout(RoomKind::Library, Edge::Front, 3., 6.)
            .plan()
            .unwrap();
        let set = arrangement(&plan, &plan.rooms[0]).unwrap();
        let chair = extent(set[4]);
        let left = chair.min[0] - extent(set[1]).max[0];
        let right = extent(set[3]).min[0] - chair.max[0];
        assert!((left - 0.19519).abs() < 0.0001 && (right - 0.19519).abs() < 0.0001);
    }

    #[test]
    fn resized_presets_report_the_full_size_fit_from_every_door_edge() {
        // Width runs along the doorway and depth runs into the room.
        for (kind, small, large, count) in [
            (RoomKind::Cinema, [4., 6.], [5., 6.], 5),
            (RoomKind::Aquarium, [3., 6.], [4., 6.], 5),
            (RoomKind::Library, [6., 3.5], [6., 4.], 21),
            (RoomKind::Dining, [6., 4.], [6., 5.], 5),
        ] {
            for edge in [Edge::Front, Edge::Left, Edge::Rear, Edge::Right] {
                let mut draft = layout(kind, edge, 6., 6.);
                for (size, fits) in [(small, false), (large, true), (small, false)] {
                    let [w, d] = match edge {
                        Edge::Left | Edge::Right => [size[1], size[0]],
                        Edge::Front | Edge::Rear => size,
                    };
                    draft.rooms[0].room.floor = Rect::between([-4., 4.], [-4. + w, 4. + d]);
                    let plan = draft.plan().unwrap();
                    let room = &plan.rooms[0];
                    let expected = if fits {
                        None
                    } else if kind == RoomKind::Dining {
                        Some(FitIssue::Door(Entrance::Room(room.id)))
                    } else {
                        Some(FitIssue::Space)
                    };
                    assert_eq!(
                        fit_issue(&plan, room),
                        expected,
                        "{kind:?} {edge:?} {size:?}"
                    );
                    let panels = walls::panels(&plan).unwrap();
                    let pieces = room_set(&plan, room, &panels, 0);
                    assert_eq!(pieces.map(|v| v.len()), fits.then_some(count));
                }
            }
        }
    }

    #[test]
    fn a_short_wall_return_can_block_a_bookcase_beyond_the_door_approach() {
        let mut draft = layout(RoomKind::Library, Edge::Front, 8., 4.);
        draft.rooms[0].offset_m = 2.;
        let plan = draft.plan().unwrap();
        let room = &plan.rooms[0];
        let set = arrangement(&plan, room).unwrap();
        assert!(clear(&plan, &[], room, &set));
        let walls = walls::panels(&plan).unwrap();
        assert!(room_set(&plan, room, &walls, 0).is_none());
        assert_eq!(fit_issue(&plan, room), Some(FitIssue::Space));
    }

    #[test]
    fn doorway_takes_priority_when_the_table_also_reaches_the_walls() {
        let plan = layout(RoomKind::Dining, Edge::Front, 3., 3.)
            .plan()
            .unwrap();
        let room = &plan.rooms[0];
        assert!(!has_space(&[], room, &arrangement(&plan, room).unwrap()));
        assert_eq!(
            fit_issue(&plan, room),
            Some(FitIssue::Door(Entrance::Room(room.id)))
        );
    }

    #[test]
    fn partial_or_unfurnished_presets_do_not_gain_size_warnings() {
        for kind in [
            RoomKind::Living,
            RoomKind::Bedroom,
            RoomKind::Study,
            RoomKind::Kitchen,
            RoomKind::Empty,
            RoomKind::Gym,
        ] {
            let plan = layout(kind, Edge::Front, 3., 3.).plan().unwrap();
            assert_ne!(fit_issue(&plan, &plan.rooms[0]), Some(FitIssue::Space));
        }
    }

    #[test]
    fn the_screen_keeps_its_sill_and_clears_the_finished_ceiling() {
        let scale = decorative_scale(mm3(projector::MODEL), 0.).unwrap();
        assert_eq!(scale, 1.);
        assert_eq!(decorative_scale(mm3("prop_am_speaker_03a"), 0.), None);
        assert!((projector::LIFT + projector::MIN[2] * scale - 0.81521).abs() < 0.0001);
        assert!(SURFACE + projector::LIFT + projector::MAX[2] * scale < 3.5035);
        let plan = layout(RoomKind::Cinema, Edge::Right, 8., 6.)
            .plan()
            .unwrap();
        let original = plan.clone();
        let room = &plan.rooms[0];
        let walls = walls::panels(&plan).unwrap();
        let parts = room_set(&plan, room, &walls, 1).unwrap();
        let target = world([-3.77, 6.956355, 6.488]);
        assert!((0..3).all(|i| (parts[0].prop.at[i] - target[i]).abs() < 0.001));
        let mut set = arrangement(&plan, room).unwrap();
        // Moving one tower 16 cm inward leaves less than the 40 mm minimum.
        set[1].y += 0.16;
        assert!(!clear(&plan, &walls, room, &set));
        assert_eq!(plan, original);
    }

    #[test]
    fn the_glass_display_fits_the_stand_and_contains_each_ornament() {
        let scale = decorative_scale(mm3(TANK), 0.).unwrap();
        let fish = decorative_scale(mm3(FISH), 0.).unwrap();
        let half = [0.326 * scale, 0.165 * scale, 0.331 * scale];
        let stand = extent(Placement {
            kind: YACHT_TABLE,
            x: 0.,
            y: 0.,
            heading: 0.,
        });
        let glass = Rect::between(
            [-0.328 * scale, -0.167 * scale],
            [0.328 * scale, 0.167 * scale],
        );
        assert!(contains(stand, glass, 0.05));
        for [x, y, z, yaw] in SCHOOL {
            assert!(yaw == 0. || yaw == 180.);
            assert!(x.abs() + 1.276 * fish < half[0]);
            assert!(y.abs() + 0.273 * fish < half[1]);
            assert!(z - 0.546 * fish > 0.752 && z + 0.657 * fish < 0.752 + half[2]);
        }
        let k = decorative_scale(mm3(ORNAMENTS), 0.).unwrap();
        for [x, y, z, yaw] in HOOKS {
            assert!(yaw == 0. || yaw == 180.);
            assert!(x.abs() - 0.754 * k > 1.276 * fish && x.abs() + 0.754 * k < half[0]);
            assert!(y.abs() + 0.181 * k < half[1]);
            assert!(z - 2.420 * k > 0.752 && z + 0.033 * k < 0.752 + half[2]);
        }
    }

    // Corners of a loaded box in the display's own frame: across the wall,
    // out from it, and up from the finished floor.
    /// The box of a leaf across the display, out from its wall and up.
    fn boxed(d: &reef::Display, p: &Piece) -> [[f32; 2]; 3] {
        let (_, corners) = super::super::facade::bounds(&p.prop).unwrap();
        let (wall, u) = (d.point(0., 0.), d.point(1., 0.));
        let along = [u[0] - wall[0], u[1] - wall[1]];
        let at = corners.map(|c| {
            let rel = [c[0] - wall[0], c[1] - wall[1]];
            [
                rel[0] * along[0] + rel[1] * along[1],
                rel[0] * along[1] - rel[1] * along[0],
                c[2] - p.level as f32 * WALL_HEIGHT - SURFACE,
            ]
        });
        std::array::from_fn(|i| [at[0][i].min(at[1][i]), at[0][i].max(at[1][i])])
    }

    fn spread(d: &reef::Display, p: &Piece, lo: [f32; 3], hi: [f32; 3]) -> [[f32; 2]; 3] {
        let (k, tilt) = if p.name == refit::WEAVE {
            let ([tilt, roll, yaw], k) = refit::pose(p.prop.tilt, p.prop.heading).unwrap();
            assert_eq!((roll, yaw), (0., p.prop.heading));
            (k, tilt)
        } else {
            let k = decorative_scale(p.prop.model, p.prop.tilt).unwrap_or(1.);
            (k, p.prop.tilt.rem_euclid(360.))
        };
        let (s, c) = (p.prop.heading - d.heading).to_radians().sin_cos();
        let (st, ct) = tilt.to_radians().sin_cos();
        let (wall, u) = (d.point(0., 0.), d.point(1., 0.));
        let along = [u[0] - wall[0], u[1] - wall[1]];
        let at: [f32; 3] = std::array::from_fn(|i| p.prop.at[i] - super::super::ORIGIN[i]);
        let rel = [at[0] - wall[0], at[1] - wall[1]];
        let across = rel[0] * along[0] + rel[1] * along[1];
        let out = rel[0] * along[1] - rel[1] * along[0];
        let up = at[2] - p.level as f32 * WALL_HEIGHT - SURFACE;
        let mut result = [[f32::INFINITY, f32::NEG_INFINITY]; 3];
        for x in [lo[0], hi[0]] {
            for y in [lo[1], hi[1]] {
                for z in [lo[2], hi[2]] {
                    let [x, y, z] = [x * k, y * k, z * k];
                    let v = ct * y - st * z;
                    let q = [
                        across + c * x - s * v,
                        out - s * x - c * v,
                        up + st * y + ct * z,
                    ];
                    for (r, q) in result.iter_mut().zip(q) {
                        *r = [r[0].min(q), r[1].max(q)];
                    }
                }
            }
        }
        result
    }

    // Loaded bounds of the garden marlin.
    const MARLIN_MIN: [f32; 3] = [-1.068, -0.273, -0.546];
    const MARLIN_MAX: [f32; 3] = [1.275, 0.270, 0.656];
    #[test]
    fn only_the_switch_turns_the_case() {
        for setting in [None, Some(""), Some("1"), Some("front")] {
            assert_eq!(case_yaw(setting), 0.);
        }
        // Its outline is the same both ways round.
        assert_eq!(case_yaw(Some("turned")), 180.);
    }

    #[test]
    fn wall_tank_turns_with_the_door_and_keeps_its_contents_behind_the_glass() {
        for (width, depth, cases, decks) in [
            (6., 8., 1, 2),
            (6., 6., 1, 2),
            (5., 6., 1, 2),
            (8., 6., 2, 3),
        ] {
            for edge in [Edge::Front, Edge::Left, Edge::Rear, Edge::Right] {
                for (level, offset) in [(0, 0.), (1, 0.5)] {
                    let [w, h] = match edge {
                        Edge::Left | Edge::Right => [depth, width],
                        Edge::Front | Edge::Rear => [width, depth],
                    };
                    let mut draft = layout(RoomKind::Aquarium, edge, w, h);
                    draft.rooms[0].offset_m = offset;
                    let plan = draft.plan().unwrap();
                    let room = &plan.rooms[0];
                    let panels = walls::panels(&plan).unwrap();
                    assert_eq!(fit_issue(&plan, room), None);
                    let d = reef::display(&plan, room).unwrap();
                    let set = room_set(&plan, room, &panels, level).unwrap();
                    // Case, sheet and lid each, then a marlin, three
                    // ornaments and three corals.
                    assert_eq!(set.len(), decks + 3 * cases + 1 + 3 + 3);
                    assert!(has_wall_tank(&set, level, &d));
                    assert!(!has_wall_tank(&set, level + 1, &d));
                    for (i, p) in set.iter().enumerate() {
                        assert!(p.prop.nosnap && p.level == level);
                        assert_eq!(p.prop.heading.rem_euclid(1.), 0.);
                        assert!(set[..i].iter().all(|q| q.prop.at != p.prop.at));
                    }
                    let tank = d.tank;
                    let [case, deep, tall] = tank.size();
                    // One solid top under all the glass, below its base and
                    // behind the front. The front edge has no gaps.
                    let mut runs = Vec::new();
                    for p in &set[..decks] {
                        assert_eq!(p.prop.tilt, 90.);
                        assert_eq!(decorative_scale(p.prop.model, p.prop.tilt), None);
                        let half = if p.name.ends_with("02a") { 1.5 } else { 0.75 };
                        let [a, o, z] = spread(
                            &d,
                            p,
                            [-half, -0.10998995, -0.005859],
                            [half, 0.10998995, 3.59424],
                        );
                        assert!((0.005..0.015).contains(&(tank.base - z[1])));
                        assert!(o[1] < tank.front() + reef::REVEAL && o[1] > tank.front());
                        assert!(o[0] > -0.10);
                        assert!(a[0] > -width / 2. && a[1] < width / 2.);
                        runs.push(a);
                    }
                    runs.sort_by(|a, b| a[0].total_cmp(&b[0]));
                    assert!(runs[0][0] < -tank.span() * 0.5);
                    assert!(runs.last().unwrap()[1] > tank.span() * 0.5);
                    assert!(runs.windows(2).all(|r| r[1][0] <= r[0][1] + 0.001));
                    let (mut shoal, mut corals) = (Vec::new(), Vec::new());
                    for (i, set) in set[decks..].chunk_by(|_, b| b.name != TANK).enumerate() {
                        let middle = tank.center(i).unwrap();
                        let [a, o, z] =
                            spread(&d, &set[0], [-0.328, -0.167, 0.], [0.328, 0.167, 0.331]);
                        let glass = [middle - case / 2., middle + case / 2.];
                        assert!((a[0] - glass[0]).abs() < 0.002 && (a[1] - glass[1]).abs() < 0.002);
                        assert!((o[0] - reef::END).abs() < 0.002);
                        assert!((o[1] - tank.front()).abs() < 0.002);
                        assert!((z[0] - tank.base).abs() < 0.001 && z[1] < 3.33);
                        // One matte sheet spans the case in both directions,
                        // clear of the 150 mm wall lining. The pale fringe
                        // stays outside the glass, and both long edges are
                        // out of sight inside the decks.
                        assert_eq!(set[1].name, refit::WEAVE);
                        let [a, back, z] = spread(&d, &set[1], refit::WEAVE_MIN, refit::WEAVE_MAX);
                        let fringe = (a[1] - a[0]) * (1. - refit::WEAVE_PLAIN / 2.07324) * 0.5;
                        assert!(a[0] + fringe <= glass[0] && a[1] - fringe >= glass[1]);
                        assert!(a[0] > -width / 2. && a[1] < width / 2.);
                        assert!(back[0] > 0.150 && back[1] < o[1] - deep * 0.6);
                        assert!((0.205..0.262).contains(&back[1]));
                        assert!(z[0] < tank.base - 0.05 && z[1] > tank.rim() + 0.05);
                        assert!(z[0] > -0.44 && z[1] < WALL_HEIGHT - SURFACE);
                        assert_eq!(set[2].name, sheet::WALNUT);
                        let [a, o, z] = boxed(&d, &set[2]);
                        assert!(a[0] <= glass[0] && a[1] >= glass[1]);
                        assert!(a[0] > -width / 2. && a[1] < width / 2.);
                        assert!(o[0] > reef::END && o[1] > tank.front());
                        // It lies on the rim and below the ceiling, which is
                        // at 3.445 m under another floor.
                        assert!((0.005..0.02).contains(&(z[0] - tank.rim())), "{z:?}");
                        assert!(z[1] + SURFACE < 3.44, "{z:?}");
                        let swims = |p: &&Piece| [FISH, ORNAMENTS].contains(&p.name);
                        for p in set[3..].iter().filter(swims) {
                            let marlin = p.name == FISH;
                            let [a, o, z] = if marlin {
                                spread(&d, p, MARLIN_MIN, MARLIN_MAX)
                            } else {
                                spread(&d, p, ORNAMENTS_MIN, ORNAMENTS_MAX)
                            };
                            assert!(a[0] > glass[0] + 0.05 && a[1] < glass[1] - 0.05);
                            assert!(o[0] > back[1] + 0.05 && o[1] < tank.front() - 0.10);
                            assert!(z[0] > tank.base + 0.38 * tall);
                            // The hooks end at the rim, behind the canopy.
                            assert!(z[1] < tank.rim() + if marlin { -0.10 } else { 0.005 });
                            shoal.push([a, o, z]);
                        }
                        for p in set[3..].iter().filter(|p| !swims(p)) {
                            let known = CORALS.iter().find(|c| c.name == p.name).unwrap();
                            let [a, o, z] = spread(&d, p, known.min, known.max);
                            assert!(a[0] > glass[0] + 0.05 && a[1] < glass[1] - 0.05);
                            assert!(o[0] > back[1] && o[1] < tank.front() - 0.10);
                            // The foot is in the sand, the top in the lower
                            // half of the water.
                            assert!(z[0] > tank.base && z[0] < tank.base + 0.08 * tall);
                            assert!(z[1] < tank.base + 0.50 * tall);
                            corals.push([a, o, z]);
                        }
                    }
                    assert_eq!((shoal.len(), corals.len()), (4, 3));
                    shoal.extend(corals);
                    for (i, a) in shoal.iter().enumerate().take(4) {
                        assert!(
                            shoal[i + 1..]
                                .iter()
                                .all(|b| (0..3).any(|j| a[j][0] > b[j][1] || b[j][0] > a[j][1])),
                            "{width} {i} {a:?}"
                        );
                    }
                }
            }
        }
    }

    /// Fish and corals stay between the dark leaf and the front glass, no fish
    /// meets another piece, and no lamp is close enough to burn one out.
    #[test]
    fn a_tank_gets_cloths_at_its_ends_where_no_stone_shows() {
        use sheet::{Look, Stone, leaf};
        let draft = layout(RoomKind::Aquarium, Edge::Left, 6., 6.);
        let plan = draft.plan().unwrap();
        let d = reef::display(&plan, &plan.rooms[0]).unwrap();
        assert_eq!(refit::water_ends(&d, [0., refit::CEILING], &[]).len(), 4);
        for stone in [Stone::Grey, Stone::Pale] {
            // A leaf at one end which looks into the tank, and one which looks
            // out of it.
            let at = |out: bool| {
                let [x, y] = d.point(d.width * 0.5 - 0.12, 1.5);
                let ([a, b], [p, q]) = (d.point(0., 0.), d.point(1., 0.));
                let yaw = (q - b).atan2(p - a).to_degrees();
                let look = Look::Side(if out { yaw } else { yaw + 180. });
                let k = 3.6 / stone.size()[0];
                leaf(stone, [x, y, 1.75], look, true, k)
            };
            let floor = [0., refit::CEILING];
            let cloths = |out| refit::water_ends(&d, floor, &[at(out)]).len();
            assert_eq!(cloths(false), 2);
            // Only marble is drawn from behind.
            assert_eq!(cloths(true), if stone == Stone::Grey { 4 } else { 2 });
        }
    }

    /// One case where the wall takes two has a passage at each end.
    #[test]
    fn a_tank_which_stands_free_shows_stone_at_its_ends() {
        use sheet::Stone;
        for (door, across, along) in [(Edge::Front, 0, 1), (Edge::Right, 1, 0)] {
            let size = if across == 0 { [8., 7.] } else { [7., 8.] };
            let plan = layout(RoomKind::Aquarium, door, size[0], size[1]).plan().unwrap();
            let room = &plan.rooms[0];
            let d = reef::one_case(&plan, room, &walls::panels(&plan).unwrap()).unwrap();
            let free = |i: usize| room.floor.max[i] - room.floor.min[i];
            assert!(d.width < free(across) - 1.);
            for (stone, high) in [(Stone::Pale, 3.495), (Stone::Grey, 3.65)] {
                let all = refit::free_ends(&d, [4., high], stone);
                for side in [-1., 1.] {
                    let out = d.point(side, 0.)[across] - d.point(0., 0.)[across];
                    let ends = [0., d.tank.front() + reef::REVEAL];
                    let ends = ends.map(|v| d.point(side * d.width * 0.5, v));
                    let from_middle = |p: &Extra| {
                        let [a, b] = super::super::facade::bounds(p).unwrap().1;
                        ((a[across] + b[across]) * 0.5 - d.point(0., 0.)[across]) * out
                    };
                    let own: Vec<_> = all.iter().filter(|p| from_middle(p) > 0.).collect();
                    // Behind the pane, and no more than a hand into the passage.
                    let deep = own.iter().map(|p| from_middle(p) - d.width * 0.5);
                    assert!(deep.clone().all(|v| (0.03..0.12).contains(&v)), "{own:?}");
                    let mut way = [0.; 3];
                    way[across] = -out;
                    assert!(own.iter().all(|p| refit::drawn(p, way)), "{own:?}");
                    let (low, up) = (
                        ends[0][along].min(ends[1][along]),
                        ends[0][along].max(ends[1][along]),
                    );
                    for (i, j) in (0..=20).flat_map(|i| (0..=20).map(move |j| (i, j))) {
                        let v = low + 0.01 + (up - low - 0.02) * i as f32 / 20.;
                        let z = 4. + high * j as f32 / 20.;
                        let closed = own.iter().any(|p| {
                            let [a, b] = super::super::facade::bounds(p).unwrap().1;
                            a[along] < v && v < b[along] && a[2] < z && z < b[2]
                        });
                        assert!(closed, "{door:?} {side} {v} {z}: {own:?}");
                    }
                }
                println!("{door:?} {stone:?}: {} leaves", all.len());
            }
        }
    }

    #[test]
    fn a_styled_tank_is_clear_bright_and_burns_nothing() {
        // The power of a lamp over the square of the distance, as bright as an
        // eye sees its colour. A coral with 6700 of the pale light was white at
        // the tips (HomeScout 20261222-051624-099), and an eye sees 0.77 of
        // that light. For the blue lamps this was not seen in the game.
        const BURNT: f32 = 6000. * 0.77;
        let wide = [(6.5, 6.), (7., 6.), (8., 6.), (9.5, 7.), (11.5, 7.)];
        let sizes = [(6., 6.), (5., 6.), (5.5, 6.)].into_iter().chain(wide);
        // The tank looks to one side and to the other.
        let stones = [(Stone::Pale, Edge::Left), (Stone::Grey, Edge::Right)];
        for ((width, depth), (stone, door)) in sizes.flat_map(|s| stones.map(|t| (s, t))) {
            let draft = layout(RoomKind::Aquarium, door, depth, width);
            let plan = draft.plan().unwrap();
            let room = &plan.rooms[0];
            let panels = walls::panels(&plan).unwrap();
            let d = reef::display(&plan, room).unwrap();
            let mut set = room_set(&plan, room, &panels, 0).unwrap();
            assert!(has_wall_tank(&set, 0, &d));
            let mut less = set.clone();
            let ends = refit::ends(&plan, &d);
            let floor = (0, refit::CEILING);
            quiet_tank(&mut set, &d, floor, true, (stone, ends));
            quiet_tank(&mut less, &d, floor, false, (stone, ends));
            assert_eq!(less.len() + 4, set.len());
            let same = |a: &Piece, b: &Piece| (a.name, a.prop) == (b.name, b.prop);
            assert!(less.iter().all(|p| set.iter().any(|q| same(p, q))));
            assert!(has_wall_tank(&set, 0, &d) && !has_wall_tank(&set, 1, &d));
            let one = d.tank.count == 1;
            // The same stone as the walls over the pane, or dark wood.
            let over = if stone == Stone::Pale {
                [Stone::SlimPale, Stone::Pale84]
            } else {
                [Stone::SlimWalnut, Stone::Walnut]
            };
            let new = [
                refit::BED,
                refit::WATER.model(),
                refit::DEEP,
                refit::FRONT,
                over[0].model(),
                over[1].model(),
                MAHI,
                MACKEREL,
                TANG,
                PERMIT,
            ];
            let known = GROWTH.iter().map(|c| c.name).chain(new);
            let known: Vec<_> = known.collect();
            assert!(set.iter().all(|p| known.contains(&p.name)));

            let (wall, u) = (d.point(0., 0.), d.point(1., 0.));
            let along = [u[0] - wall[0], u[1] - wall[1]];
            // Across the display, out from its wall and up from the floor.
            let own = |at: [f32; 3]| {
                let q: [f32; 3] = std::array::from_fn(|i| at[i] - super::super::ORIGIN[i]);
                let rel = [q[0] - wall[0], q[1] - wall[1]];
                [
                    rel[0] * along[0] + rel[1] * along[1],
                    rel[0] * along[1] - rel[1] * along[0],
                    q[2] - SURFACE,
                ]
            };
            let extent = |p: &Extra, [lo, hi]: [[f32; 3]; 2]| {
                let mut out = [[f32::INFINITY, f32::NEG_INFINITY]; 3];
                for i in 0..8 {
                    let corner = std::array::from_fn(|j| [lo, hi][i >> j & 1][j] * p.scale);
                    let t = super::super::site::turned(corner, p);
                    let q = own(std::array::from_fn(|j| p.at[j] + t[j]));
                    for (r, q) in out.iter_mut().zip(q) {
                        *r = [r[0].min(q), r[1].max(q)];
                    }
                }
                out
            };

            // The linings of the walls stand before both ends.
            let inner = d.width * 0.5 - 0.20;
            let leaf = [[-0.007, -0.0083, -0.001], [0.029, 1.5171, 2.958]];
            let sheets = |name: &str, own| -> Vec<[[f32; 2]; 3]> {
                let all = set.iter().filter(|p| p.name == name);
                all.map(|p| extent(&p.prop, own)).collect()
            };
            let lying = sheets(refit::BED, leaf);
            let hung = sheets(refit::WATER.model(), refit::WATER.bounds());
            assert_eq!(lying.len(), d.tank.count);
            assert!((1..=2).contains(&hung.len()), "{width} x {depth}");
            let wall = d.width * 0.5 - 0.03;
            for (row, edge) in [(&lying, d.tank.base), (&hung, 0.)] {
                let low = row.iter().map(|r| r[0][0]).fold(9., f32::min);
                let high = row.iter().map(|r| r[0][1]).fold(-9., f32::max);
                // Up to the leaves of a thin wall, and not through it.
                assert!(
                    low < -wall && low > -wall - 0.03 && high > wall && high < wall + 0.03,
                    "{width} x {depth}: {low} to {high}"
                );
                assert!(row.windows(2).all(|r| r[0][0][1] > r[1][0][0]));
                assert!(row.iter().all(|r| r[2][0] >= edge - 0.10));
            }
            // Their foot is under the top of the marble.
            let bed = d.tank.base + refit::BED_TOP - 0.01;
            let mut back = 0_f32;
            for r in &hung {
                back = back.max(r[1][1]);
                assert!(r[1][0] > 0.150);
                // Side by side each one goes all the way up, over the deck each
                // one goes all the way across. The ceiling is at 3.487 m.
                let up = r[2][0] < bed && r[2][1] > 3.49;
                let along = r[0][0] < -wall && r[0][1] > wall;
                assert!(up || along, "{width} x {depth}: {r:?}");
                assert!(r[2][0] > -0.10 && r[2][1] < 3.53);
            }
            let up = hung.iter().map(|r| r[2]);
            assert!(up.clone().any(|z| z[0] < bed) && up.clone().any(|z| z[1] > 3.49));
            let joint = up.clone().map(|z| z[1]).fold(9., f32::min);
            assert!(up.clone().map(|z| z[0]).fold(0., f32::max) < joint);
            // The open line in the leaf runs far behind the front pane.
            let bed_of = |p: &&Piece| p.name == refit::BED;
            for p in set.iter().filter(bed_of) {
                let (at, _, _) = sheet::open_line(&p.prop).unwrap();
                let at = own(std::array::from_fn(|i| at[i] + super::super::ORIGIN[i]));
                assert!(at[1] < 0.9, "{width} x {depth}: {at:?}");
            }
            for r in &lying {
                // Under the edge of the stone front, which is 0.055 m high.
                assert!(r[2][1] < d.tank.base + 0.055 && r[1][0] < back);
                assert!((r[1][1] - d.tank.front() - 0.010).abs() < 0.001);
            }

            // The framed pane and the leaves over it close the front from the
            // stone to the ceiling, 3.487 m over the finished floor.
            let parts = |name: &str, own| {
                let of = set.iter().filter(move |p| p.name == name);
                of.map(move |p| extent(&p.prop, own)).collect::<Vec<_>>()
            };
            let panes = parts(refit::FRONT, refit::FRONT_BOX);
            let leaves: Vec<_> = over
                .iter()
                .flat_map(|s| parts(s.model(), s.bounds()))
                .collect();
            // Two in one place up to about 7 m, and side by side in wider rooms.
            // The broad post of the frame is at both ends.
            assert_eq!(panes.len(), 2, "{width} x {depth}");
            assert_eq!(panes[0][0][1] < panes[1][0][1] - 1., width > 7.);
            let yaw = |i: usize| {
                let mut of = set.iter().filter(|p| p.name == refit::FRONT);
                of.nth(i).unwrap().prop.heading
            };
            assert!(((yaw(0) - yaw(1)).abs() - 180.).abs() < 0.01);
            for (row, ends) in [(&panes, ends), (&leaves, [0.025; 2])] {
                if row.is_empty() {
                    continue;
                }
                let half = d.width * 0.5;
                let low = row.iter().map(|r| r[0][0]).fold(9., f32::min);
                let high = row.iter().map(|r| r[0][1]).fold(-9., f32::max);
                // Into the leaves of a thin wall, and not through them. The
                // posts end just inside the stone, or it would hide them.
                let into = [low + half, half - high].map(|v| v.max(-0.03));
                assert!(into[0] < ends[0] && into[1] < ends[1], "{low} to {high}");
                assert!(low > -half - 0.03 && high < half + 0.03, "{low} to {high}");
                let posts = std::ptr::eq(row, &panes);
                // A pane which reaches the ceiling can be a little larger.
                let by = if panes[0][2][1] > 3.486 { 0.055 } else { 0.012 };
                let shows = into[0] > ends[0] - by && into[1] > ends[1] - by;
                assert!(!posts || shows, "{width} x {depth}: {low} to {high}");
                let sides = d.tank.front() - 0.20..d.tank.front() + 0.011;
                assert!(
                    row.iter()
                        .all(|r| sides.contains(&r[1][0]) && sides.contains(&r[1][1]))
                );
            }
            let top = panes[0][2][1];
            // The lower bar, 0.100 m high at its natural size, ends under the
            // edge of the stone front.
            let k = (panes[0][2][1] - panes[0][2][0]) / 2.2031;
            let bar = panes[0][2][0] + 0.100 * k;
            let low = panes[0][2][0] - d.tank.base;
            assert!(
                bar < d.tank.base + 0.055 && low > -0.12,
                "{width} x {depth}: {low}"
            );
            assert!(
                top > 3.486 || !leaves.is_empty(),
                "{width} x {depth}: {top}"
            );
            assert!(leaves.len() <= 3, "{width} x {depth}: {}", leaves.len());
            assert!(
                leaves
                    .iter()
                    .all(|r| r[2][0] < top && r[2][1] > 3.487 && r[2][1] < 3.60)
            );

            let lamps = super::super::lights::tank(0, &d);
            assert_eq!(lamps.len(), 4);
            // Behind the bars of the frame.
            let pane = panes.iter().map(|r| r[1][0]).fold(9., f32::min);
            assert!(lamps.iter().all(|l| own(l.position())[1] < pane - 0.06));
            // The light on a face at `at` which looks out of the tank.
            let lit = |at: [f32; 3], l: &super::super::lights::Light| {
                let q = own(l.position());
                let to: [f32; 3] = std::array::from_fn(|i| q[i] - at[i]);
                let far = to.iter().map(|v| v * v).sum::<f32>().sqrt();
                let left = (1. - (far / l.range()).powi(4)).max(0.).powi(2);
                l.power() * to[1].max(0.) / far.powi(3) * left
            };

            // The blue pane closes the water from wall to wall, and from under
            // the marble into the ceiling. Two lamps hang behind it.
            let blue = parts(refit::DEEP, refit::DEEP_BOX);
            assert_eq!(blue.len(), usize::from(one));
            let deep = refit::deep_at(&d).unwrap_or(0.);
            let behind = |l: &&super::super::lights::Light| own(l.position())[1] < deep;
            assert_eq!(lamps.iter().filter(behind).count(), 2 * blue.len());
            for r in &blue {
                assert!(r[0][0] < -wall && r[0][1] > wall, "{r:?}");
                assert!(r[0][0] > -wall - 0.03 && r[0][1] < wall + 0.03, "{r:?}");
                assert!(r[2][0] < bed && r[2][0] > -0.05, "{r:?}");
                assert!(r[2][1] > 3.487 && r[2][1] < 3.64, "{r:?}");
                assert!(r[1][0] > back + 0.5 && r[1][1] < d.tank.front() - 1.5);
                // From the seats, the door and close to the glass it mirrors no
                // pale lamp. A white point was 690 of a light of which an eye
                // sees 0.77, and this is less than half of that.
                let eyes = (-4..=4).flat_map(|u| [0.6, 1., 2., 3., 5.].map(|v| (u, v)));
                let eyes = eyes.flat_map(|(u, v)| [1.2, 1.75].map(|z| (u, v, z)));
                for (u, v, z) in eyes {
                    let eye = [u as f32 * 0.5, d.tank.front() + v, z];
                    for l in lamps.iter().filter(|l| !behind(l)) {
                        let q = own(l.position());
                        let part = (eye[1] - deep) / (eye[1] - deep + q[1] - deep);
                        let on = std::array::from_fn(|i| match i {
                            1 => deep,
                            _ => eye[i] + (q[i] - eye[i]) * part,
                        });
                        let seen = lit(on, l) * l.bright() / l.power();
                        assert!(seen < 0.5 * 690. * 0.77, "{width}: {seen} at {on:?}");
                    }
                }
            }

            // The light on the back of the water, 2 m over the floor: blue, and
            // darker towards the walls at both ends.
            let across = (-9..=9).map(|n| {
                let at = [inner * n as f32 / 9., back, 2.];
                lamps.iter().map(|l| lit(at, l)).sum::<f32>()
            });
            let across: Vec<_> = across.collect();
            let mean = across.iter().sum::<f32>() / across.len() as f32;
            assert!(mean > 4500., "{width} x {depth}: {mean}");
            let ends = across[0].max(across[18]);
            assert!(ends < 0.5 * mean, "{width} x {depth}: {across:?}");
            let mut seen: Vec<[[f32; 2]; 3]> = Vec::new();
            for p in &set {
                let coral = GROWTH.iter().find(|c| c.name == p.name);
                let fish = [
                    (MAHI, MAHI_BOX),
                    (MACKEREL, MACKEREL_BOX),
                    (TANG, TANG_BOX),
                    (PERMIT, PERMIT_BOX),
                ];
                let fish = fish.iter().find(|f| f.0 == p.name);
                let at = match (coral, fish) {
                    (Some(c), _) => extent(&p.prop, [c.min, c.max]),
                    (_, Some((_, [lo, hi]))) => spread(&d, p, *lo, *hi),
                    _ => continue,
                };
                let why = format!("{width} x {depth}: {} at {at:?}", p.name);
                assert!(at[0][0] > -inner && at[0][1] < inner, "{why}");
                assert!(
                    at[1][0] > back && at[1][1] < d.tank.front(),
                    "{why}, {back}"
                );
                assert!(at[2][1] < d.tank.rim() - 0.10, "{why}");
                // The blue pane goes through nothing.
                let hidden = at[1][1] < deep;
                assert!(!one || hidden || at[1][0] > deep + 0.01, "{why}, {deep}");
                for l in &lamps {
                    let q = own(l.position());
                    let gap: f32 = (0..3)
                        .map(|i| (at[i][0] - q[i]).max(q[i] - at[i][1]).max(0.).powi(2))
                        .sum();
                    // Less than half of the light comes through the blue pane.
                    let most = if hidden && one { 2. } else { 1. } * BURNT;
                    assert!(
                        l.bright() / gap < most,
                        "{why}: {} from {q:?}",
                        l.bright() / gap
                    );
                }
                // What a visitor sees of it has light from the front.
                let mid = [0, 1, 2].map(|i| match i {
                    1 => at[i][1],
                    _ => (at[i][0] + at[i][1]) * 0.5,
                });
                let on = lamps.iter().map(|l| lit(mid, l)).sum::<f32>();
                let kelp = p.name == KELP.name;
                assert!(kelp || on > 700., "{why}: {on}");
                if fish.is_some() {
                    assert!(at[2][0] > d.tank.base + 0.20, "{why}");
                    assert!(on > 1500., "{why}: {on}");
                    let meets = |b: &[[f32; 2]; 3]| {
                        (0..3).all(|j| at[j][0] < b[j][1] && b[j][0] < at[j][1])
                    };
                    assert!(!seen.iter().any(meets), "{why} meets another");
                    seen.push(at);
                }
            }
            assert_eq!(seen.len(), LOOSE.len());
            // As little for the storey above as from the halls.
            for l in &lamps {
                let up = WALL_HEIGHT - SURFACE - own(l.position())[2];
                assert!(0.385 * l.power() / (up * up) < 1400.);
            }
        }
    }

    #[test]
    fn the_fish_on_a_table_have_no_threads_and_are_lit() {
        let plan = layout(RoomKind::Aquarium, Edge::Front, 4., 6.);
        let plan = plan.plan().unwrap();
        let panels = walls::panels(&plan).unwrap();
        let mut set = room_set(&plan, &plan.rooms[0], &panels, 0).unwrap();
        let before = set.len();
        quiet_table(&mut set);
        assert_eq!(set.len(), before);
        assert!(!set.iter().any(|p| [FISH, ORNAMENTS].contains(&p.name)));
        let (at, yaw) = set.iter().find_map(small_tank).unwrap();
        let (s, c) = yaw.to_radians().sin_cos();
        // Across the case, back from its middle and up from its bottom.
        let own = |q: [f32; 3]| {
            let [x, y, z] = std::array::from_fn(|i| q[i] - at[i]);
            [c * x + s * y, c * y - s * x, z]
        };
        let half = [CASE_HALF, CASE_FRONT];
        let lamps = super::super::lights::small_tank(at, yaw);
        // Behind the front pane, so that its outside stays dark.
        for l in &lamps {
            let [x, y, z] = own(l.position());
            assert!(x.abs() < half[0] && y > 0.02 - half[1] && y < 0., "{x} {y}");
            // No more light on the floor above than from the halls.
            let up = WALL_HEIGHT - SURFACE - STAND_TOP - z;
            assert!(0.385 * l.power() / (up * up) < 1400.);
        }
        let boxes = [(MAHI, MAHI_BOX), (PERMIT, PERMIT_BOX), (SPONGE, SPONGE_BOX)];
        let mut seen: Vec<[[f32; 2]; 3]> = Vec::new();
        for p in &set {
            let Some((_, b)) = boxes.iter().find(|b| b.0 == p.name) else {
                continue;
            };
            let k = decorative_scale(p.prop.model, p.prop.tilt).unwrap();
            let (s, c) = (p.prop.heading - yaw).to_radians().sin_cos();
            let mid = own(p.prop.at);
            let mut r = [[9_f32, -9_f32]; 3];
            for n in 0..8 {
                let [x, y, z] = std::array::from_fn(|i| b[n >> i & 1][i] * k);
                let q = [mid[0] + c * x - s * y, mid[1] + s * x + c * y, mid[2] + z];
                for (r, q) in r.iter_mut().zip(q) {
                    *r = [r[0].min(q), r[1].max(q)];
                }
            }
            let why = format!("{} at {r:?}", p.name);
            assert!(
                (0..2).all(|i| r[i][0] > 0.02 - half[i] && r[i][1] < half[i] - 0.02),
                "{why}"
            );
            // The fish swim over the stones and under the rim. The coral stands
            // in the sand, which is about 0.06 m deep.
            let coral = p.name == SPONGE;
            let low = if coral { 0.02..0.06 } else { 0.36..0.45 };
            assert!(
                low.contains(&r[2][0]) && r[2][1] < CASE_HIGH - 0.04,
                "{why}"
            );
            let mut lit = 0.;
            for l in &lamps {
                let q = own(l.position());
                let gap = (0..3).map(|i| (r[i][0] - q[i]).max(q[i] - r[i][1]).max(0.).powi(2));
                let gap = gap.sum::<f32>();
                assert!(
                    l.power() / gap < 6000.,
                    "{why}: {} from {q:?}",
                    l.power() / gap
                );
                // The side which a visitor sees.
                let to = [q[0] - mid[0], q[1] - r[1][0], q[2] - mid[2]];
                let far = to.iter().map(|v| v * v).sum::<f32>().sqrt();
                lit += l.power() * -to[1].min(0.) / far.powi(3);
            }
            assert!(coral || lit > 1500., "{why}: {lit}");
            let meets = |b: &[[f32; 2]; 3]| (0..3).all(|j| r[j][0] < b[j][1] && b[j][0] < r[j][1]);
            assert!(!seen.iter().any(meets), "{why} meets another");
            seen.push(r);
        }
        assert_eq!(seen.len(), FEW.len());
    }

    #[test]
    fn spawn_transport_keeps_the_scale_and_the_pitch_apart() {
        for scale in [0.02, 0.59, 2.47, 8.49, 8.50] {
            for pitch in [0., 85.] {
                let tilt = sized(scale, pitch);
                assert_eq!(tilt % 360., pitch);
                for name in [TANK, FISH, ORNAMENTS] {
                    let k = decorative_scale(mm3(name), tilt).unwrap();
                    assert!((k - scale).abs() < 0.00001);
                }
            }
        }
        // One turn still marks an unscaled accent.
        assert_eq!(decorative_scale(mm3(TANK), 0.), Some(TANK_SCALE));
        assert_eq!(decorative_scale(mm3(FISH), 0.), Some(FISH_SCALE));
        assert_eq!(decorative_scale(mm3(ORNAMENTS), 0.), Some(HOOK_SCALE));
    }

    #[test]
    fn a_door_through_the_feature_wall_never_leaves_half_a_wall_tank() {
        let mut draft = layout(RoomKind::Aquarium, Edge::Front, 6., 6.);
        let mut next = Layout::from_design(&Design::default()).unwrap().rooms[1];
        next.room.floor = Rect::between([-4., 10.], [2., 15.]);
        next.room.spec.kind = RoomKind::Study;
        next.room.spec.door = RoomDoor::Single;
        next.door_edge = Edge::Front;
        next.offset_m = 0.;
        draft.rooms.push(next);
        let plan = draft.plan().unwrap();
        let room = &plan.rooms[0];
        let panels = walls::panels(&plan).unwrap();
        assert!(reef::display(&plan, room).is_none());
        assert!(room_set(&plan, room, &panels, 0).is_none());
        assert!(matches!(fit_issue(&plan, room), Some(FitIssue::Door(_))));
        // A wall that only lacks the length keeps the smaller tank.
        let plan = layout(RoomKind::Aquarium, Edge::Front, 4., 6.)
            .plan()
            .unwrap();
        let panels = walls::panels(&plan).unwrap();
        let set = room_set(&plan, &plan.rooms[0], &panels, 0).unwrap();
        assert_eq!(set[0].name, "mint_yacht_dining_table_01a");
        assert_eq!(set.len(), 5);
        assert!(set.iter().all(|p| p.prop.tilt == 0.));
    }

    #[test]
    fn queen_bed_and_nightstands_fit_as_a_set_or_leave_the_door_clear() {
        let mut draft = layout(RoomKind::Bedroom, Edge::Front, 6., 5.);
        draft.upstairs = true;
        let plan = draft.plan().unwrap();
        let room = &plan.rooms[0];
        let furniture = arrangement(&plan, room).unwrap();
        let [bed, left, right] = [0, 1, 2].map(|i| extent(furniture[i]));
        assert!((bed.min[1] - room.floor.min[1] - 2.372212).abs() < 0.0001);
        assert!((room.floor.max[1] - bed.max[1] - 0.30).abs() < 0.0001);
        assert!((bed.min[0] - left.max[0] - 0.096855).abs() < 0.0001);
        assert!((right.min[0] - bed.max[0] - 0.096855).abs() < 0.0001);
        let walls = walls::panels(&plan).unwrap();
        assert_eq!(room_set(&plan, room, &walls, 1).unwrap().len(), 3);
        let mut neighbour = Layout::from_design(&Design::default()).unwrap().rooms[1];
        neighbour.room.floor = Rect::between([-4., 9.], [2., 14.]);
        neighbour.room.spec.door = RoomDoor::Single;
        neighbour.door_edge = Edge::Front;
        neighbour.offset_m = 0.;
        draft.rooms.push(neighbour);
        let shared = draft.plan().unwrap();
        let walls = walls::panels(&shared).unwrap();
        assert!(room_set(&shared, &shared.rooms[0], &walls, 1).is_none());
    }

    #[test]
    fn an_adjoining_entrance_keeps_the_entire_living_set_out_of_the_way() {
        let mut draft = layout(RoomKind::Living, Edge::Front, 4., 4.);
        let mut neighbour = Layout::from_design(&Design::default()).unwrap().rooms[1];
        neighbour.room.floor = Rect::between([-4., 8.], [0., 12.]);
        neighbour.room.spec.door = RoomDoor::Double;
        neighbour.door_edge = Edge::Front;
        neighbour.offset_m = 0.;
        draft.rooms.push(neighbour);
        let plan = draft.plan().unwrap();
        let walls = walls::panels(&plan).unwrap();
        assert!(room_set(&plan, &plan.rooms[0], &walls, 0).is_none());
    }

    #[test]
    fn a_shared_door_on_the_screen_wall_stays_clear() {
        let mut draft = layout(RoomKind::Cinema, Edge::Right, 8., 6.);
        let mut neighbour = Layout::from_design(&Design::default()).unwrap().rooms[1];
        neighbour.room.floor = Rect::between([-8., 4.], [-4., 10.]);
        neighbour.door_edge = Edge::Right;
        neighbour.room.spec.door = RoomDoor::Double;
        neighbour.offset_m = 0.;
        draft.rooms.push(neighbour);
        let plan = draft.plan().unwrap();
        let walls = walls::panels(&plan).unwrap();
        let check = sample_checker(&plan);
        assert_eq!(
            check(&plan.rooms[0]),
            Some(FitIssue::Door(Entrance::Room(neighbour.room.id)))
        );
        assert!(room_set(&plan, &plan.rooms[0], &walls, 0).is_none());
    }

    #[test]
    fn study_desk_supports_the_light_and_computer_on_the_selected_floor() {
        let mut layout = layout(RoomKind::Study, Edge::Left, 5., 4.);
        layout.upstairs = true;
        layout.rooms[0].room.floor = Rect::between([4., 7.], [9., 11.]);
        let plan = layout.plan().unwrap();
        let copy = plan.clone();
        let room = &plan.rooms[0];
        let walls = walls::panels(&plan).unwrap();
        let pieces = room_set(&plan, room, &walls, 1).unwrap();
        let higher = room_set(&plan, room, &walls, 2).unwrap();
        assert_eq!(pieces.len(), 4);
        for ((p, q), at) in pieces.iter().zip(&higher).zip([
            [8.36, 8.82, 4.018006],
            [8.47, 8.26, 4.768049],
            [8.32, 9., 4.768537],
            [7.43, 9., 4.024572],
        ]) {
            assert_eq!((p.level, q.level), (1, 2));
            assert!((0..3).all(|j| (p.prop.at[j] - world(at)[j]).abs() < 0.001));
            assert_eq!(p.prop.at[..2], q.prop.at[..2]);
            assert!((q.prop.at[2] - p.prop.at[2] - WALL_HEIGHT).abs() < 0.00002);
        }
        let positions = arrangement(&plan, room).unwrap();
        let (desk, chair) = (extent(positions[0]), extent(positions[1]));
        assert!((0.053..0.055).contains(&(desk.min[0] - chair.max[0])));
        assert!(desk.max[0] < 8.80 && chair.min[0] > 5.30);
        let top = |index: usize, kind| {
            extent(Placement {
                kind,
                x: pieces[index].prop.at[0] - super::super::ORIGIN[0],
                y: pieces[index].prop.at[1] - super::super::ORIGIN[1],
                heading: pieces[index].prop.heading,
            })
        };
        let lamp = top(1, TASK_LAMP);
        let laptop = top(2, LAPTOP);
        assert!(contains(desk, lamp, 0.05) && contains(desk, laptop, 0.05));
        assert!(!intersects(lamp, laptop));
        assert_eq!(plan, copy);
    }

    #[test]
    fn a_neighbour_opening_behind_the_desk_omits_the_whole_study() {
        let mut draft = layout(RoomKind::Study, Edge::Front, 5., 4.);
        draft.upstairs = true;
        let mut next = Layout::from_design(&Design::default()).unwrap().rooms[1];
        next.room.floor = Rect::between([-4., 8.], [1., 12.]);
        next.room.spec.door = RoomDoor::Single;
        next.door_edge = Edge::Front;
        next.offset_m = 0.;
        draft.rooms.push(next);
        let plan = draft.plan().unwrap();
        let room = &plan.rooms[0];
        let walls = walls::panels(&plan).unwrap();
        assert_eq!(
            obstructed_by(&plan, room),
            Some(super::super::super::mansionplan::Entrance::Room(
                next.room.id
            ))
        );
        assert!(room_set(&plan, room, &walls, 1).is_none());
    }

    #[test]
    fn upstairs_kitchen_clears_the_open_entrance_and_spaces_all_three_cases() {
        let mut draft = layout(RoomKind::Kitchen, Edge::Left, 5., 4.);
        draft.upstairs = true;
        draft.rooms[0].room.floor = Rect::between([4., 7.], [9., 11.]);
        let plan = draft.plan().unwrap();
        let room = &plan.rooms[0];
        let walls = walls::panels(&plan).unwrap();
        let set = room_set(&plan, room, &walls, 1).unwrap();
        assert_eq!(set.len(), 3);
        for (piece, at) in set.iter().zip([
            [8.74, 10.21, 4.018],
            [8.64, 8.92, 4.018],
            [8.72, 7.71, 4.018],
        ]) {
            assert_eq!(piece.prop.heading, 270.);
            assert!((0..3).all(|i| (piece.prop.at[i] - world(at)[i]).abs() < 0.001));
        }
        let placements = arrangement(&plan, room).unwrap();
        let [fridge, sink, range] = [0, 1, 2].map(|i| extent(placements[i]));
        assert!((fridge.min[1] - sink.max[1] - 0.064).abs() < 0.001);
        assert!((sink.min[1] - range.max[1] - 0.06325).abs() < 0.001);
        assert!(fridge.max[1] < 10.66 && range.min[1] > 7.34);
        for item in [fridge, sink, range] {
            assert!(item.max[0] < 8.75 && item.min[0] > 7.83);
        }
    }

    #[test]
    fn an_opposed_opening_removes_the_whole_kitchen_run() {
        let mut draft = layout(RoomKind::Kitchen, Edge::Front, 5., 4.);
        draft.upstairs = true;
        let mut neighbour = Layout::from_design(&Design::default()).unwrap().rooms[1];
        neighbour.room.floor = Rect::between([-4., 8.], [1., 12.]);
        neighbour.room.spec.door = RoomDoor::Single;
        neighbour.door_edge = Edge::Front;
        neighbour.offset_m = 0.;
        draft.rooms.push(neighbour);
        let plan = draft.plan().unwrap();
        let room = &plan.rooms[0];
        let walls = walls::panels(&plan).unwrap();
        assert!(arrangement(&plan, room).is_some());
        assert!(obstructed_by(&plan, room).is_some());
        assert!(room_set(&plan, room, &walls, 1).is_none());
    }

    #[test]
    fn a_shrunken_room_never_gets_a_partial_arrangement() {
        for kind in [
            RoomKind::Living,
            RoomKind::Bedroom,
            RoomKind::Study,
            RoomKind::Kitchen,
            RoomKind::Cinema,
            RoomKind::Dining,
            RoomKind::Library,
            RoomKind::Aquarium,
        ] {
            let plan = layout(kind, Edge::Front, 3., 3.).plan().unwrap();
            assert!(room_set(&plan, &plan.rooms[0], &[], 0).is_none());
        }
    }
}
