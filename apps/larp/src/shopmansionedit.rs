//! Editable floor plan in local metres. The unpartitioned area is usable
//! open space. Doors can lead to another room or directly into this space.
pub use super::super::mansiontrial::{
    Feature, Furniture, Garden, Material, Mood, RoomChoice, Style, Windows,
};
use super::*;
use std::collections::VecDeque;

const GRID: f32 = 0.5;
const RADIUS: f32 = 0.45;
const WALL_HALF_WIDTH: f32 = 0.15;
pub(crate) const WALK_CLEARANCE: f32 = RADIUS + WALL_HALF_WIDTH;
pub(crate) const MAX_ROOMS: usize = 16;
pub(crate) const LANDING: Rect = Rect {
    min: [-1.25, 1.],
    max: [1.25, 3.],
};
const MAX_SIDE: f32 = 80.;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    Front,
    Right,
    Rear,
    Left,
}

impl Edge {
    pub(crate) fn wall(self, floor: Rect) -> Span {
        floor.edges()[match self {
            Self::Front => 0,
            Self::Rear => 1,
            Self::Left => 2,
            Self::Right => 3,
        }]
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    /// Identity stays stable across moves, even between wings.
    pub room: Room,
    pub door_edge: Edge,
    /// Along the selected edge, measured from its midpoint.
    pub offset_m: f32,
    /// Look of the room. It never changes the geometry.
    pub choice: RoomChoice,
}

/// What the player chose for the whole house. Every floor of a drawing holds
/// the same, and None is automatic.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct HouseChoice {
    pub style: Option<Style>,
    /// Half of the house, seen from the street, which holds the stairs.
    pub stair: Option<Side>,
    /// Floor of the halls, and of rooms without a choice of their own.
    pub floor: Option<Material>,
    /// Color and strength of the lamps. None is the one of the style.
    pub light: Option<Mood>,
    /// What stands on the terrace towards the garden. None is hedges and two
    /// sunbeds, if the house has objects left for them.
    pub garden: Option<Garden>,
    /// Id of a building plot.
    pub plot: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    pub upstairs: bool,
    pub house: Rect,
    pub front: FrontDoor,
    pub front_x: f32,
    pub garden_x: f32,
    /// A word of the first drawings, which never said what was built. It
    /// stays in the record. See `HouseChoice::floor`.
    pub hall_finish: Finish,
    pub rooms: Vec<Placement>,
    pub garage: GarageSpec,
    pub garage_y: f32,
    pub roof: Roof,
    pub choice: HouseChoice,
    /// Glass in the outside walls of this floor: street, garden, left, right.
    pub windows: [Windows; 4],
}

struct Geometry {
    rooms: Vec<Room>,
    doors: Vec<Door>,
    walls: Vec<Span>,
    garage: Garage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutError {
    HouseSize,
    Landing,
    RoomLimit,
    DuplicateId(RoomId),
    RoomSize(RoomId),
    Outside(RoomId),
    Overlap(RoomId, RoomId),
    DoorSpace(Entrance),
    NoPath(Entrance),
    UnreachableFloor,
    PlotTooSmall,
    Structure(PlanError),
}

impl From<PlanError> for LayoutError {
    fn from(err: PlanError) -> Self {
        Self::Structure(err)
    }
}

fn snapped(v: f32) -> bool {
    v.is_finite() && v % GRID == 0.
}

pub(super) fn valid_box(r: Rect, min_side: f32) -> bool {
    (0..2).all(|a| {
        snapped(r.min[a])
            && snapped(r.max[a])
            && (min_side..=MAX_SIDE).contains(&(r.max[a] - r.min[a]))
    })
}

pub(super) fn fits(outer: Rect, inner: Rect) -> bool {
    (0..2).all(|a| outer.min[a] <= inner.min[a] && outer.max[a] >= inner.max[a])
}

pub(super) fn intersects(a: Rect, b: Rect) -> bool {
    (0..2).all(|i| a.min[i] < b.max[i] && a.max[i] > b.min[i])
}

fn opening(
    edge: Span,
    centre: f32,
    width: f32,
    entrance: Entrance,
    height: f32,
) -> Result<Door, LayoutError> {
    let span = Span::centered(edge.axis, edge.at, centre, width);
    if !centre.is_finite() || span.low < edge.low + 0.25 || span.high > edge.high - 0.25 {
        return Err(LayoutError::DoorSpace(entrance));
    }
    Ok(Door {
        entrance,
        span,
        height,
    })
}

impl Layout {
    /// Empty floor with its own front, garden and garage access.
    pub fn blank(width_m: u8, depth_m: u8, garage: GarageSpec) -> Self {
        let half = f32::from(width_m) * 0.5;
        let depth = f32::from(depth_m);
        Self {
            upstairs: false,
            house: Rect {
                min: [-half, 0.],
                max: [half, depth],
            },
            front: FrontDoor::Double,
            front_x: 0.,
            garden_x: 0.,
            hall_finish: Finish::Limestone,
            rooms: Vec::new(),
            garage,
            garage_y: depth * 0.5,
            roof: Roof::Flat,
            choice: HouseChoice::default(),
            windows: Default::default(),
        }
    }

    /// Import the actual dimensions and finishes. No preset-specific rules
    /// apply after this point. A room can leave its original row or wing.
    pub fn from_design(design: &Design) -> Result<Self, LayoutError> {
        let plan = design.plan()?;
        let rooms = plan
            .rooms
            .into_iter()
            .map(|room| Placement {
                door_edge: match room.id.row {
                    Row::Front => Edge::Rear,
                    Row::Rear => Edge::Front,
                },
                room,
                offset_m: 0.,
                choice: RoomChoice::default(),
            })
            .collect();
        Ok(Self {
            upstairs: false,
            house: plan.house,
            front: design.front_door,
            front_x: 0.,
            garden_x: 0.,
            hall_finish: design.hall_finish,
            rooms,
            garage: design.garage,
            garage_y: plan.halls[1].center()[1],
            roof: design.roof,
            choice: HouseChoice::default(),
            windows: Default::default(),
        })
    }

    fn geometry(&self) -> Result<Geometry, LayoutError> {
        use LayoutError::*;
        let house = self.house;
        if !valid_box(house, 6.)
            || house.min[1] != 0.
            || house.min[0] < -MAX_SIDE
            || house.max[0] > MAX_SIDE
        {
            return Err(HouseSize);
        }
        self.roof.validate()?;
        // The rest of the garage waits in the drawing for its bays.
        let parked = self.garage.bays > 0;
        GarageSpec {
            bays: self.garage.bays.max(1),
            ..self.garage
        }
        .validate()?;
        if self.rooms.len() > MAX_ROOMS {
            return Err(RoomLimit);
        }
        let mut doors = vec![
            opening(
                Edge::Front.wall(house),
                self.front_x,
                self.front.width(),
                Entrance::Front(self.front),
                3.,
            )?,
            opening(
                Edge::Rear.wall(house),
                self.garden_x,
                3.,
                Entrance::Garden,
                3.,
            )?,
        ];
        let mut rooms: Vec<Room> = Vec::with_capacity(self.rooms.len());
        for &Placement {
            room,
            door_edge,
            offset_m,
            ..
        } in &self.rooms
        {
            let Room { id, floor, spec } = room;
            if !valid_box(floor, 3.) {
                return Err(RoomSize(id));
            }
            if !fits(house, floor) {
                return Err(Outside(id));
            }
            for other in &rooms {
                if other.id == id {
                    return Err(DuplicateId(id));
                }
                if intersects(other.floor, floor) {
                    return Err(Overlap(other.id, id));
                }
            }
            let edge = door_edge.wall(floor);
            let facade = door_edge.wall(house);
            if edge.at == facade.at {
                return Err(DoorSpace(Entrance::Room(id)));
            }
            let (width, height) = spec.door.size(edge.high - edge.low);
            let centre = (edge.low + edge.high) * 0.5 + offset_m;
            doors.push(opening(edge, centre, width, Entrance::Room(id), height)?);
            rooms.push(room);
        }
        let along = 2.0..=house.max[1] - 2.;
        if !snapped(self.garage_y) || parked && !along.contains(&self.garage_y) {
            return Err(DoorSpace(Entrance::HouseSide));
        }
        let garage = if parked {
            self.garage.layout(house, self.garage_y, &mut doors)
        } else {
            Garage::none(house)
        };
        // Only the ground floor opens onto the drive, street or garden.
        // Keep the plot bounds so changing floors never moves the model.
        if self.upstairs {
            doors.retain(|d| matches!(d.entrance, Entrance::Room(_)));
        }
        let floors = std::iter::once(house)
            .chain((parked && !self.upstairs).then_some(garage.floor))
            .chain(rooms.iter().map(|r| r.floor));
        let walls = cut_walls(floors, &doors)?;
        for d in &doors {
            for w in &walls {
                // A T junction must never run through a door opening.
                if w.axis != d.span.axis
                    && w.at > d.span.low
                    && w.at < d.span.high
                    && w.low <= d.span.at
                    && w.high >= d.span.at
                {
                    return Err(DoorSpace(d.entrance));
                }
            }
        }
        Ok(Geometry {
            rooms,
            doors,
            walls,
            garage,
        })
    }

    /// Check a moving preview with the same wall and doorway rules as Apply.
    /// Leave the access flood fill, floor partition and roof for confirmation.
    pub(crate) fn check_geometry(&self) -> Result<(), LayoutError> {
        self.geometry().map(drop)
    }

    pub(crate) fn check_landing(&self) -> Result<(), LayoutError> {
        if !fits(self.house, LANDING)
            || self.rooms.iter().any(|p| intersects(p.room.floor, LANDING))
        {
            return Err(LayoutError::Landing);
        }
        Ok(())
    }

    /// The same drawing with a garage of this many bays, or without one. Its
    /// door stays where it was as far as the house still has that wall.
    pub(crate) fn with_bays(&self, bays: u8) -> Self {
        let mut out = self.clone();
        out.garage.bays = bays;
        out.garage_y = out.garage_y.min(out.house.max[1] - 2.).max(2.);
        out
    }

    pub fn plan(&self) -> Result<Plan, LayoutError> {
        let house = self.house;
        let Geometry {
            rooms,
            doors,
            walls,
            garage,
        } = self.geometry()?;
        if self.upstairs {
            self.check_landing()?;
        }
        check_access(house, &walls, &doors, &rooms, self.upstairs, &[], &[])?;
        let halls = open_floor(house, &rooms);
        let mut roof = self.roof.faces(house);
        if !self.upstairs && !garage.bays.is_empty() {
            roof.extend(Roof::Flat.faces(garage.floor));
        }
        let grounds = Rect {
            min: [house.min[0], -2.],
            max: [house.max[0], house.max[1] + 2.],
        };
        let bounds = grounds.union(garage.floor).union(garage.driveway);
        Ok(Plan {
            bounds,
            house,
            halls,
            hall_finish: self.hall_finish,
            rooms,
            garage,
            doors,
            walls,
            roof,
        })
    }

    /// Validate against the real plot before replacing a working layout.
    /// All changes, including simultaneous room swaps, commit together.
    pub fn apply(&mut self, plot: Rect, edit: impl FnOnce(&mut Self)) -> Result<Plan, LayoutError> {
        let mut proposal = self.clone();
        edit(&mut proposal);
        let plan = proposal.plan()?;
        if !fits(plot, plan.bounds) {
            return Err(LayoutError::PlotTooSmall);
        }
        *self = proposal;
        Ok(plan)
    }
}

/// Private design session. Only valid layouts enter the history. Preparing
/// a new preview never changes the purchased property or its furnishings.
pub struct Editor {
    plot: Rect,
    current: Layout,
    undo: VecDeque<Layout>,
    redo: Vec<Layout>,
}

impl Editor {
    pub fn new(plot: Rect, layout: Layout) -> Result<Self, LayoutError> {
        if !fits(plot, layout.plan()?.bounds) {
            return Err(LayoutError::PlotTooSmall);
        }
        Ok(Self {
            plot,
            current: layout,
            undo: VecDeque::new(),
            redo: Vec::new(),
        })
    }

    pub fn current(&self) -> &Layout {
        &self.current
    }

    /// Call on confirmation of a move, not once per input or draw frame.
    pub fn change(&mut self, edit: impl FnOnce(&mut Layout)) -> Result<Plan, LayoutError> {
        let prior = self.current.clone();
        let plan = self.current.apply(self.plot, edit)?;
        if self.current != prior {
            if self.undo.len() == 32 {
                self.undo.pop_front();
            }
            self.undo.push_back(prior);
            self.redo.clear();
        }
        Ok(plan)
    }

    pub fn undo(&mut self) -> bool {
        let Some(last) = self.undo.pop_back() else {
            return false;
        };
        self.redo.push(std::mem::replace(&mut self.current, last));
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(next) = self.redo.pop() else {
            return false;
        };
        self.undo
            .push_back(std::mem::replace(&mut self.current, next));
        true
    }
}

// Partition the remaining floor into disjoint rectangles. Adjacent empty
// strips share the same piece whenever their X extents agree.
fn open_floor(house: Rect, rooms: &[Room]) -> Vec<Rect> {
    let mut ys = vec![house.min[1], house.max[1]];
    for r in rooms {
        ys.extend([r.floor.min[1], r.floor.max[1]]);
    }
    ys.sort_by(f32::total_cmp);
    ys.dedup();
    let mut result: Vec<Rect> = Vec::new();
    for pair in ys.windows(2) {
        let (y, end) = (pair[0], pair[1]);
        let mut occupied: Vec<Rect> = rooms
            .iter()
            .map(|r| r.floor)
            .filter(|r| r.min[1] <= y && r.max[1] >= end)
            .collect();
        occupied.sort_by(|a, b| a.min[0].total_cmp(&b.min[0]));
        let mut left = house.min[0];
        let mut strip = |right: f32, next: f32| {
            if right > left {
                if let Some(r) = result
                    .iter_mut()
                    .find(|r| r.min[0] == left && r.max == [right, y])
                {
                    r.max[1] = end;
                } else {
                    result.push(Rect::between([left, y], [right, end]));
                }
            }
            left = next;
        };
        for block in occupied {
            strip(block.min[0], block.max[0]);
        }
        strip(house.max[0], house.max[0]);
    }
    result
}

// Test the cut wall geometry rather than assuming a room door connects
// to the foyer. Stay inside the house. Never route through the garden,
// driveway or exterior walls. This is a design check, not a physics probe.
pub(super) fn check_access(
    house: Rect,
    walls: &[Span],
    doors: &[Door],
    rooms: &[Room],
    upstairs: bool,
    solids: &[Rect],
    stops: &[[f32; 2]],
) -> Result<(), LayoutError> {
    // A 1.5 m single door leaves 0.30 m for the centre of the walker,
    // so even an off-grid opening contains a quarter-metre sample.
    const STEP: f32 = 0.25;

    #[derive(Clone, Copy, PartialEq)]
    enum Access {
        Blocked,
        Clear,
        Reached,
    }
    use Access::*;

    let [x, y] = house.min;
    let width = ((house.max[0] - x) / STEP) as usize + 1;
    let depth = ((house.max[1] - y) / STEP) as usize + 1;
    // Keep the walker inside the footprint even at exterior openings.
    let inset = (RADIUS / STEP).ceil() as usize;
    let mut cells = vec![Blocked; width * depth];
    for j in inset..depth - inset {
        cells[j * width + inset..(j + 1) * width - inset].fill(Clear);
    }

    // Rasterize each expanded wall once, clipping garage walls to the grid.
    let blocked = |low: f32, high: f32, origin: f32, count: usize, margin: f32| {
        let first = ((low - origin - margin) / STEP).floor() + 1.;
        let end = ((high - origin + margin) / STEP).ceil();
        let clip = |i: f32| i.clamp(0., count as f32) as usize;
        clip(first)..clip(end)
    };
    let mut cover = |left, right, front, rear, margin| {
        let xs = blocked(left, right, x, width, margin);
        for j in blocked(front, rear, y, depth, margin) {
            cells[j * width + xs.start..j * width + xs.end].fill(Blocked);
        }
    };
    for w in walls {
        match w.axis {
            Axis::X => cover(w.low, w.high, w.at, w.at, WALK_CLEARANCE),
            Axis::Y => cover(w.at, w.at, w.low, w.high, WALK_CLEARANCE),
        }
    }
    // Solids already include the thickness of the panel or guard. Only
    // the walker's radius remains to be added to their measured footprint.
    for r in solids {
        cover(r.min[0], r.max[0], r.min[1], r.max[1], RADIUS);
    }
    let index = |p: [f32; 2]| {
        let nearest = |offset: f32, count: usize| {
            ((offset / STEP).round() as usize).clamp(inset, count - 1 - inset)
        };
        let i = nearest(p[0] - x, width);
        let j = nearest(p[1] - y, depth);
        j * width + i
    };
    let start = index(if upstairs {
        LANDING.center()
    } else {
        doors[0].span.center()
    });
    if cells[start] == Blocked {
        if upstairs {
            return Err(LayoutError::Landing);
        }
        return Err(LayoutError::NoPath(doors[0].entrance));
    }
    let mut queue = VecDeque::from([start]);
    cells[start] = Reached;
    while let Some(at) = queue.pop_front() {
        for next in [at - 1, at + 1, at - width, at + width] {
            // No perimeter sample is walkable, so the queue never wraps.
            if cells[next] == Clear {
                cells[next] = Reached;
                queue.push_back(next);
            }
        }
    }
    for r in rooms {
        if cells[index(r.floor.center())] != Reached {
            return Err(LayoutError::NoPath(Entrance::Room(r.id)));
        }
    }
    for d in doors {
        if !matches!(d.entrance, Entrance::GarageSide | Entrance::Vehicle(_))
            && cells[index(d.span.center())] != Reached
        {
            return Err(LayoutError::NoPath(d.entrance));
        }
    }
    if stops.iter().any(|&p| cells[index(p)] != Reached) {
        return Err(LayoutError::Landing);
    }
    // A sealed pocket of usable open floor may contain no door or room centre.
    if cells.contains(&Clear) {
        return Err(LayoutError::UnreachableFloor);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn blank() -> Layout {
        Layout::blank(28, 20, Design::default().garage)
    }

    fn room(n: usize, x: f32, y: f32) -> Placement {
        Placement {
            room: Room {
                id: RoomId {
                    side: Side::Left,
                    pair: n,
                    row: Row::Front,
                },
                spec: RoomSpec {
                    kind: RoomKind::Library,
                    door: RoomDoor::Single,
                    finish: Finish::Oak,
                },
                floor: Rect::between([x, y], [x + 6., y + 6.]),
            },
            door_edge: Edge::Right,
            offset_m: 0.,
            choice: RoomChoice::default(),
        }
    }

    fn assert_area(plan: &Plan) {
        let area = |r: Rect| (r.max[0] - r.min[0]) * (r.max[1] - r.min[1]);
        let mut parts = plan.halls.clone();
        parts.extend(plan.rooms.iter().map(|r| r.floor));
        assert_eq!(
            parts.iter().copied().map(area).sum::<f32>(),
            area(plan.house)
        );
        for (i, &a) in parts.iter().enumerate() {
            assert!(parts[..i].iter().all(|&b| !intersects(a, b)));
        }
    }

    #[test]
    fn undo_restores_a_removed_room_and_failed_moves_keep_redo() {
        let start = blank();
        let mut editor = Editor::new(start.plan().unwrap().bounds, start.clone()).unwrap();
        editor.change(|p| p.rooms.push(room(0, -8., 8.))).unwrap();
        editor.change(|p| p.rooms.clear()).unwrap();
        assert!(editor.undo());
        assert_eq!(editor.current().rooms.len(), 1);
        assert!(editor.change(|p| p.rooms.push(room(1, -6., 8.))).is_err());
        assert!(editor.redo());
        assert_eq!(editor.current(), &start);
        assert!(editor.undo());
        editor.change(|p| p.front = FrontDoor::Pivot).unwrap();
        assert!(!editor.redo());
        assert!(editor.undo());
        assert!(editor.undo());
        assert_eq!(editor.current(), &start);
        assert!(!editor.undo());
    }

    #[test]
    fn a_drawing_without_a_garage_is_the_house_without_its_garage() {
        for side in [Side::Left, Side::Right] {
            for attachment in [Attachment::Attached, Attachment::Detached] {
                for upstairs in [false, true] {
                    let mut l = Layout::from_design(&Design::default()).unwrap();
                    (l.garage.side, l.garage.attachment) = (side, attachment);
                    l.upstairs = upstairs;
                    let bare = l.with_bays(0).plan().unwrap();
                    assert_eq!(bare, l.plan().unwrap().without_garage().unwrap());
                    assert_eq!(l.with_bays(0).with_bays(l.garage.bays), l);
                }
            }
        }
        // The builders of the first drawings know no house without one.
        let mut first = Design::default();
        first.garage.bays = 0;
        assert!(first.plan().is_err());
    }

    #[test]
    fn garage_variants_keep_open_access_when_imported() {
        for mut design in [Design::default(), Design::guest_wing()] {
            for side in [Side::Left, Side::Right] {
                for attachment in [Attachment::Attached, Attachment::Detached] {
                    for drive in [Drive::Front, Drive::OuterSide] {
                        for bays in GARAGE_BAYS {
                            design.garage = GarageSpec {
                                side,
                                attachment,
                                drive,
                                bays,
                                depth_m: 12,
                            };
                            let layout = Layout::from_design(&design).unwrap();
                            let plan = layout.plan().unwrap();
                            assert_eq!(plan.garage.bays.len(), bays as usize);
                            assert_eq!(
                                plan.garage.path.is_some(),
                                attachment == Attachment::Detached
                            );
                            assert_area(&plan);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn editable_presets_preserve_their_actual_geometry() {
        for design in [Design::default(), Design::guest_wing()] {
            let original = design.plan().unwrap();
            let imported = Layout::from_design(&design).unwrap().plan().unwrap();
            assert_eq!(imported.rooms, original.rooms);
            assert_eq!(imported.doors, original.doors);
            assert_eq!(imported.walls, original.walls);
            assert_eq!(imported.garage, original.garage);
            assert_eq!(imported.roof, original.roof);
            assert_eq!(imported.bounds, original.bounds);
            assert_area(&imported);
        }
    }

    #[test]
    fn blank_plan_can_add_move_resize_redoor_and_remove_a_room() {
        let mut draft = blank();
        let site = Rect::between([-60., -25.], [60., 60.]);
        assert_eq!(draft.plan().unwrap().halls, vec![draft.house]);
        draft
            .apply(site, |p| p.rooms.push(room(0, -12., 3.)))
            .unwrap();
        let plan = draft
            .apply(site, |p| {
                let r = &mut p.rooms[0];
                r.room.floor = Rect::between([2., 11.5], [10., 19.]);
                r.room.spec.kind = RoomKind::Cinema;
                r.door_edge = Edge::Front;
                r.offset_m = 1.;
                p.garage.attachment = Attachment::Detached;
                p.garage.side = Side::Left;
                p.garage.bays = 8;
                p.roof = Roof::Gable { rise_m: 4 };
                p.front_x = 3.;
            })
            .unwrap();
        assert_area(&plan);
        assert_eq!(plan.garage.bays.len(), 8);
        assert!(plan.garage.path.is_some());
        assert_eq!(plan.doors[0].span.center(), [3., 0.]);
        assert_eq!(plan.doors[2].span.center(), [7., 11.5]);
        assert_eq!(
            draft.apply(site, |p| p.rooms.clear()).unwrap().halls,
            vec![draft.house]
        );
    }

    #[test]
    fn hall_clearance_accounts_for_wall_thickness_and_off_grid_doors() {
        let mut p = blank();
        let mut barrier = room(0, -14., 4.);
        barrier.room.floor.max = [13., 8.];
        barrier.door_edge = Edge::Front;
        p.rooms.push(barrier);
        assert_eq!(p.check_geometry(), Ok(()));
        assert_eq!(p.plan(), Err(LayoutError::NoPath(Entrance::Garden)));

        // The hall centre is between editing grid lines. The door centre
        // is halfway between access samples as well.
        p.rooms[0].room.floor.max[0] = 12.5;
        p.rooms[0].offset_m = 0.125;
        assert_area(&p.plan().unwrap());
    }

    #[test]
    fn reject_sealed_open_floor_even_when_all_doors_are_reachable() {
        let mut p = blank();
        let mut a = room(0, -14., 4.);
        let mut b = room(1, -9., 0.);
        a.room.floor.max = [-6., 10.];
        b.room.floor.max = [-6., 4.];
        p.rooms = vec![a, b];
        assert_eq!(p.plan(), Err(LayoutError::UnreachableFloor));

        // A narrow void without space to stand needs no access.
        p.rooms[1].room.floor.min[0] = -13.;
        assert_area(&p.plan().unwrap());

        // Leave a path along the left wall into the front corner.
        p.rooms[1] = b;
        p.rooms[0].room.floor.min[0] = -12.5;
        assert_area(&p.plan().unwrap());
    }

    #[test]
    fn reject_rooms_that_can_only_reach_each_other() {
        let mut p = blank();
        let mut a = room(0, -8., 6.);
        let mut b = room(1, -2., 6.);
        a.offset_m = -1.25;
        b.door_edge = Edge::Left;
        b.offset_m = 1.25;
        p.rooms = vec![a, b];
        assert_eq!(
            p.plan(),
            Err(LayoutError::NoPath(Entrance::Room(a.room.id)))
        );
        p.rooms[1].door_edge = Edge::Front;
        assert_area(&p.plan().unwrap());
    }

    #[test]
    fn invalid_changes_leave_the_last_good_layout_intact() {
        let mut p = blank();
        p.rooms.push(room(0, -10., 2.));
        let old = p.clone();
        let site = p.plan().unwrap().bounds;
        assert!(matches!(
            p.apply(site, |p| p.rooms.push(room(1, -9., 1.))),
            Err(LayoutError::Overlap(..))
        ));
        assert!(matches!(
            p.apply(site, |p| p.rooms.push(room(1, 12., 1.))),
            Err(LayoutError::Outside(..))
        ));
        assert_eq!(
            p.apply(site, |p| p.garage.bays = 8),
            Err(LayoutError::PlotTooSmall)
        );
        assert!(
            p.apply(site, |p| p.rooms[0].room.floor.max[0] = f32::NAN)
                .is_err()
        );
        assert!(p.apply(site, |p| p.rooms[0].offset_m = 4.).is_err());
        assert_eq!(p, old);
    }

    #[test]
    fn a_wall_cannot_cross_the_main_door() {
        let mut p = blank();
        p.rooms.push(room(0, 0., 0.));
        assert!(matches!(
            p.plan(),
            Err(LayoutError::DoorSpace(Entrance::Front(_)))
        ));
    }
}
