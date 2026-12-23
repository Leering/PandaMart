//! One coordinate system for the wall-sized aquarium. The room, its lights,
//! the fit check and the desk model all read the same display. Measure
//! across the feature wall and out from it, in drawing metres.
use super::{Axis, Door, Plan, Rect, Room, RoomKind, room_heading, walls};

pub const TANK: &str = "prop_am_terrarium_reptile_02a";
pub const END: f32 = 0.215; // 150 mm return plus fitting clearance
const JOINT: f32 = 0.018;
const MAX_WIDTH: f32 = 5.58;
// Loaded bounds of the terrarium, centred on its pivot.
const OUTER: [f32; 3] = [0.656, 0.334, 0.331];
const RIM: f32 = 3.32;
// Compact bays keep the surveyed tank on its table. Two cases cover the
// widest wall that still leaves the object pool room for the house.
const MIN_ROOM: f32 = 5.;
const MAX_CASES: usize = 2;
/// The polished front stands clear of the glass and hides the slab edge.
pub const REVEAL: f32 = 0.04;
/// Both plinth and lining stop here at each end of the wall.
pub const RETURN: f32 = 0.155;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aquarium {
    pub count: usize,
    pub scale: f32,
    pub inset: f32,
    pub base: f32,
}

impl Aquarium {
    /// The glass uses uniform scale. Divide extra-wide walls into adjoining
    /// bays rather than pushing one oversized case through the ceiling.
    pub fn fit(wall: f32, depth: f32) -> Option<Self> {
        if !(3.0..=80.).contains(&wall) || !(3.0..=80.).contains(&depth) {
            return None;
        }
        let span = wall - END * 2.;
        // Leave the existing 1.3 m door approach plus clearance.
        let max = MAX_WIDTH.min((depth - END - 1.42) * OUTER[0] / OUTER[1]);
        let count = ((span + JOINT) / (max + JOINT)).ceil() as usize;
        let scale = (span - JOINT * (count - 1) as f32) / (OUTER[0] * count as f32);
        // The spawned scale travels as a whole number of hundredths.
        let scale = (scale * 100. + 0.001).floor() / 100.;
        Some(Self {
            count,
            scale,
            inset: END + OUTER[1] * scale * 0.5,
            base: (RIM - OUTER[2] * scale).min(0.752),
        })
    }

    pub fn center(self, index: usize) -> Option<f32> {
        (index < self.count).then(|| {
            (index as f32 - (self.count - 1) as f32 * 0.5) * (OUTER[0] * self.scale + JOINT)
        })
    }

    /// Width, depth and height of one case.
    pub fn size(self) -> [f32; 3] {
        OUTER.map(|v| v * self.scale)
    }

    /// Glass from end to end, including the joints.
    pub fn span(self) -> f32 {
        self.size()[0] * self.count as f32 + JOINT * (self.count - 1) as f32
    }

    pub fn front(self) -> f32 {
        self.inset + OUTER[1] * self.scale * 0.5
    }

    pub fn rim(self) -> f32 {
        self.base + OUTER[2] * self.scale
    }
}

/// Steps of an aquarium, for a house which cannot carry the largest.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Size {
    /// The compact tank on its table.
    Table,
    /// One case in the middle of the wall.
    One,
    /// As many cases as the wall takes.
    Full,
}

/// A fitted display. `heading` turns the glass to face the entrance.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Display {
    pub tank: Aquarium,
    pub heading: f32,
    pub width: f32,
    pub depth: f32,
    wall: [f32; 2],
}

impl Display {
    /// `across` runs along the feature wall from its middle, `out` runs
    /// from the wall line toward the entrance.
    pub fn point(&self, across: f32, out: f32) -> [f32; 2] {
        let (s, c) = self.heading.to_radians().sin_cos();
        [
            self.wall[0] + c * across + s * out,
            self.wall[1] + s * across - c * out,
        ]
    }

    fn area(&self, half: f32, near: f32, far: f32) -> Rect {
        Rect::between(self.point(-half, near), self.point(half, far))
    }

    /// Everything a visitor could walk into, from the wall to the plinth.
    pub fn footprint(&self) -> Rect {
        self.area(
            self.width * 0.5 - RETURN,
            0.,
            self.tank.front() + REVEAL + 0.01,
        )
    }

    pub fn glass(&self) -> Rect {
        self.area(self.tank.span() * 0.5, END, self.tank.front())
    }
}

fn overlaps(a: Rect, b: Rect) -> bool {
    (0..2).all(|i| a.min[i] < b.max[i] && b.min[i] < a.max[i])
}

/// Both sides of an opening which furniture must leave clear.
pub fn approach(door: &Door) -> Rect {
    let s = door.span;
    let [a, b] = [s.low - 0.35, s.high + 0.35];
    let [c, d] = [s.at - 1.30, s.at + 1.30];
    match s.axis {
        Axis::X => Rect::between([a, c], [b, d]),
        Axis::Y => Rect::between([c, a], [d, b]),
    }
}

/// Why the tank of a room stands on its table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unfit {
    /// The room is too narrow or not deep enough.
    Small,
    /// The wall takes more cases than a house can carry.
    Wide,
    /// A door opens where the tank would stand, also one of another room.
    Door,
}

/// The reason why `display` has none, for the desk.
pub fn unfit(plan: &Plan, room: &Room) -> Option<Unfit> {
    let (axis, _) = room.inward(plan)?;
    let [depth, width] = [axis, 1 - axis].map(|i| room.floor.max[i] - room.floor.min[i]);
    if width < MIN_ROOM || depth < MIN_ROOM {
        return Some(Unfit::Small);
    }
    if Aquarium::fit(width, depth).is_none_or(|t| t.count > MAX_CASES) {
        return Some(Unfit::Wide);
    }
    display(plan, room).is_none().then_some(Unfit::Door)
}

/// The feature wall is the one opposite the room's own door.
fn frame(plan: &Plan, room: &Room) -> Option<Display> {
    if room.spec.kind != RoomKind::Aquarium {
        return None;
    }
    let inward @ (axis, sign) = room.inward(plan)?;
    let floor = room.floor;
    let size = |i: usize| floor.max[i] - floor.min[i];
    let (depth, width) = (size(axis), size(1 - axis));
    let tank = Aquarium::fit(width, depth)?;
    if width < MIN_ROOM || depth < MIN_ROOM || tank.count > MAX_CASES {
        return None;
    }
    let mut wall = floor.center();
    wall[axis] = if sign > 0. {
        floor.max[axis]
    } else {
        floor.min[axis]
    };
    Some(Display {
        tank,
        heading: room_heading(inward).rem_euclid(360.),
        width,
        depth,
        wall,
    })
}

/// None keeps the smaller tank on its table, with its own fit check.
pub fn display(plan: &Plan, room: &Room) -> Option<Display> {
    frame(plan, room)?;
    display_within(plan, room, &walls::panels(plan).ok()?)
}

pub fn display_within(plan: &Plan, room: &Room, panels: &[walls::Panel]) -> Option<Display> {
    clear(plan, panels, frame(plan, room)?)
}

fn clear(plan: &Plan, panels: &[walls::Panel], d: Display) -> Option<Display> {
    let (body, glass) = (d.footprint(), d.glass());
    (!plan.doors.iter().any(|door| overlaps(body, approach(door)))
        && !panels.iter().any(|p| overlaps(glass, p.footprint())))
    .then_some(d)
}

/// One case where the full display takes several. It stands free of the side
/// walls, so its own ends have to be closed.
pub fn one_case(plan: &Plan, room: &Room, panels: &[walls::Panel]) -> Option<Display> {
    let full = frame(plan, room)?;
    if full.tank.count == 1 {
        return clear(plan, panels, full);
    }
    let widest = MAX_WIDTH.min((full.depth - END - 1.42) * OUTER[0] / OUTER[1]);
    let width = widest + 2. * END - 0.001;
    let tank = Aquarium::fit(width, full.depth).filter(|t| t.count == 1)?;
    clear(
        plan,
        panels,
        Display {
            tank,
            width,
            ..full
        },
    )
}

#[cfg(test)]
mod tests {
    use super::super::{
        Design, RoomDoor,
        edit::{Edge, Layout},
    };
    use super::*;

    #[test]
    fn one_piece_between_the_returns_even_if_the_door_moves() {
        let a = Aquarium::fit(6., 8.).unwrap();
        assert_eq!(a.count, 1);
        assert_eq!(a.center(0), Some(0.));
        assert_eq!(a.center(1), None);
        assert!((5.560..=5.5701).contains(&a.size()[0]));
        assert!((a.rim() - RIM).abs() < 0.001);
        assert!(a.front() < 3.06);
    }

    #[test]
    fn glass_clears_the_opening_ceiling_and_returns_on_every_half_metre() {
        for w in 6..=160 {
            for d in 6..=160 {
                let (wall, depth) = (w as f32 / 2., d as f32 / 2.);
                let a = Aquarium::fit(wall, depth).unwrap();
                assert!(a.base >= 0.5 && a.rim() < 3.33);
                assert!(depth - a.front() >= 1.419);
                let half = a.scale * OUTER[0] / 2.;
                // Rounding the scale down can only widen the two end reveals.
                let spare = wall * 0.5 - END - a.span() * 0.5;
                assert!((-0.0001..0.0034 * a.count as f32).contains(&spare));
                let mut edge = -a.span() * 0.5;
                for i in 0..a.count {
                    let center = a.center(i).unwrap();
                    assert!((center - half - edge).abs() < 0.0001);
                    edge = center + half + JOINT;
                }
                assert!((edge - JOINT - a.span() * 0.5).abs() < 0.0001);
            }
        }
        for v in [f32::NAN, f32::INFINITY, -2., 0., 81.] {
            assert!(Aquarium::fit(v, 6.).is_none());
            assert!(Aquarium::fit(6., v).is_none());
        }
    }

    fn drawing(edge: Edge, [x, y]: [f32; 2], across: f32, depth: f32, offset: f32) -> Layout {
        let d = Design::default();
        let mut l = Layout::blank(28, 18, d.garage);
        l.upstairs = true;
        let mut r = Layout::from_design(&d).unwrap().rooms[0];
        r.room.spec.kind = RoomKind::Aquarium;
        r.room.spec.door = RoomDoor::Single;
        let [w, h] = match edge {
            Edge::Front | Edge::Rear => [across, depth],
            Edge::Left | Edge::Right => [depth, across],
        };
        r.room.floor = Rect::between([x, y], [x + w, y + h]);
        r.door_edge = edge;
        r.offset_m = offset;
        l.rooms.push(r);
        l
    }

    #[test]
    fn frame_follows_all_four_doors_and_shifted_rooms() {
        for (edge, axis, sign) in [
            (Edge::Front, 1, 1.),
            (Edge::Rear, 1, -1.),
            (Edge::Left, 0, 1.),
            (Edge::Right, 0, -1.),
        ] {
            for (across, depth, count) in [(6., 8., 1), (5., 6., 1), (8., 6., 2), (6., 5., 1)] {
                for at in [[-12., 4.], [3., 7.]] {
                    for offset in [0., 0.5] {
                        let plan = drawing(edge, at, across, depth, offset).plan().unwrap();
                        let room = &plan.rooms[0];
                        let d = display(&plan, room).unwrap();
                        assert_eq!((d.tank.count, d.width, d.depth), (count, across, depth));
                        let r = room.floor;
                        // The glass backs onto the wall opposite the door
                        // and stays centred on it when the door moves.
                        let (g, b) = (d.glass(), d.footprint());
                        let gap = if sign > 0. {
                            r.max[axis] - g.max[axis]
                        } else {
                            g.min[axis] - r.min[axis]
                        };
                        assert!((gap - END).abs() < 0.0001);
                        let c = 1 - axis;
                        assert!((g.center()[c] - r.center()[c]).abs() < 0.0001);
                        assert!((g.max[c] - g.min[c] - d.tank.span()).abs() < 0.0001);
                        assert!((b.max[c] - b.min[c] - across + 2. * RETURN).abs() < 0.0001);
                        for i in 0..2 {
                            assert!(b.min[i] >= r.min[i] - 0.0001);
                            assert!(b.max[i] <= r.max[i] + 0.0001);
                        }
                        assert!(plan.doors.iter().all(|p| !overlaps(b, approach(p))));
                    }
                }
            }
        }
    }

    #[test]
    fn compact_overlong_or_interrupted_walls_keep_the_smaller_tank() {
        for (across, depth) in [(4., 6.), (6., 4.), (4.5, 8.), (12., 6.)] {
            let plan = drawing(Edge::Front, [-12., 4.], across, depth, 0.)
                .plan()
                .unwrap();
            assert!(display(&plan, &plan.rooms[0]).is_none(), "{across} {depth}");
            let why = if across < 12. { Unfit::Small } else { Unfit::Wide };
            assert_eq!(unfit(&plan, &plan.rooms[0]), Some(why), "{across} {depth}");
        }
        let mut layout = drawing(Edge::Front, [-12., 2.], 6., 8., 0.);
        assert!(display(&layout.plan().unwrap(), &layout.rooms[0].room).is_some());
        assert_eq!(unfit(&layout.plan().unwrap(), &layout.rooms[0].room), None);
        // A neighbour which opens through the feature wall wins.
        let mut next = Layout::from_design(&Design::default()).unwrap().rooms[1];
        next.room.floor = Rect::between([-12., 10.], [-6., 16.]);
        next.room.spec.kind = RoomKind::Study;
        next.room.spec.door = RoomDoor::Single;
        next.door_edge = Edge::Front;
        next.offset_m = 0.;
        layout.rooms.push(next);
        let plan = layout.plan().unwrap();
        assert!(display(&plan, &plan.rooms[0]).is_none());
        assert!(display(&plan, &plan.rooms[1]).is_none());
        assert_eq!(unfit(&plan, &plan.rooms[0]), Some(Unfit::Door));
        // So does one whose door is in a side wall, close to the tank.
        let mut beside = drawing(Edge::Left, [-6., 4.], 8., 9., 0.);
        assert_eq!(unfit(&beside.plan().unwrap(), &beside.rooms[0].room), None);
        next.room.floor = Rect::between([-2., 12.], [3., 16.]);
        next.offset_m = 0.5;
        beside.rooms.push(next);
        let plan = beside.plan().unwrap();
        assert_eq!(unfit(&plan, &plan.rooms[0]), Some(Unfit::Door));
    }
}
