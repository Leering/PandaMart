//! One floor in local metres. Presets place the front threshold at [0, 0, 0].
//! The editor can slide it along X. Looking inside, +X is right, +Y runs
//! towards the garden and +Z is up. Footprints end at wall centrelines.
//! The site supplies position and heading.

use std::ops::RangeInclusive;

#[path = "shopmansionedit.rs"]
pub mod edit;
#[path = "shopmansionfinish.rs"]
pub mod finish;
#[path = "shopmansionflight.rs"]
pub mod flight;
#[path = "shopmansionfloor.rs"]
pub mod floor;
#[path = "shopmansionjamb.rs"]
pub mod jamb;
#[path = "shopmansionlining.rs"]
pub mod lining;
#[path = "shopmansionreef.rs"]
pub mod reef;
#[path = "shopmansionshaft.rs"]
pub mod shaft;
#[path = "shopmansionstair.rs"]
pub mod stair;
#[path = "shopmansiontable.rs"]
pub mod table;
#[path = "shopmansiontread.rs"]
pub mod tread;
#[path = "shopmansionwalls.rs"]
pub mod walls;

pub const PAIRS_PER_WING: RangeInclusive<usize> = 1..=3;
pub const PAIR_WIDTH_M: RangeInclusive<u8> = 5..=12;
pub const ROOM_DEPTH_M: RangeInclusive<u8> = 5..=12;
pub const HALL_WIDTH_M: RangeInclusive<u8> = 4..=8;
pub const ROOF_RISE_M: RangeInclusive<u8> = 1..=5;
pub const GARAGE_BAYS: RangeInclusive<u8> = 1..=8;
pub const GARAGE_DEPTH_M: RangeInclusive<u8> = 10..=16;
pub const WALL_HEIGHT: f32 = 4.;
const CROSS_HALL: f32 = 4.;
const BAY_WIDTH: f32 = 4.;
const AISLE: f32 = 3.;
const DETACHED_GAP: f32 = 5.;
const APPROACH: f32 = 8.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrontDoor {
    Pivot,
    Double,
    Sliding,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Finish {
    Oak,
    Limestone,
    Terrazzo,
    Walnut,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoomKind {
    Living,
    Dining,
    Kitchen,
    Bedroom,
    Bathroom,
    Dressing,
    Study,
    Library,
    Cinema,
    Gym,
    Bar,
    Vault,
    Empty,
    Aquarium,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoomDoor {
    Single,
    Double,
    Open,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoomSpec {
    pub kind: RoomKind,
    pub finish: Finish,
    pub door: RoomDoor,
}

/// A shared outer wall keeps the facade straight when resizing either wing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoomPair {
    pub width_m: u8,
    pub front: RoomSpec,
    pub rear: RoomSpec,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

impl Side {
    pub fn sign(self) -> f32 {
        match self {
            Self::Left => -1.,
            Self::Right => 1.,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Attachment {
    Attached,
    Detached,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drive {
    Front,
    OuterSide,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GarageSpec {
    pub side: Side,
    pub attachment: Attachment,
    pub drive: Drive,
    /// 0 in a drawing without a garage. See `edit::Layout::with_bays`.
    pub bays: u8,
    /// Measured from the vehicle doors to the back wall, including the aisle.
    pub depth_m: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Roof {
    Flat,
    Gable { rise_m: u8 },
    Hip { rise_m: u8 },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Design {
    pub front_door: FrontDoor,
    pub hall_width_m: u8,
    pub hall_finish: Finish,
    pub front_depth_m: u8,
    pub rear_depth_m: u8,
    /// Each wing runs from the central hall outwards.
    pub left: Vec<RoomPair>,
    pub right: Vec<RoomPair>,
    pub roof: Roof,
    pub garage: GarageSpec,
}

impl Default for Design {
    fn default() -> Self {
        use Finish::*;
        use RoomDoor::*;
        use RoomKind::*;

        let room = |kind, finish, door| RoomSpec { kind, finish, door };
        Self {
            front_door: FrontDoor::Double,
            hall_width_m: 5,
            hall_finish: Limestone,
            front_depth_m: 8,
            rear_depth_m: 9,
            left: vec![
                RoomPair {
                    width_m: 9,
                    front: room(Living, Oak, Open),
                    rear: room(Bedroom, Walnut, Double),
                },
                RoomPair {
                    width_m: 6,
                    front: room(Study, Walnut, Single),
                    rear: room(Bathroom, Limestone, Single),
                },
            ],
            right: vec![
                RoomPair {
                    width_m: 8,
                    front: room(Dining, Oak, Double),
                    rear: room(Kitchen, Terrazzo, Open),
                },
                RoomPair {
                    width_m: 7,
                    front: room(Cinema, Walnut, Single),
                    rear: room(Gym, Oak, Double),
                },
            ],
            roof: Roof::Hip { rise_m: 3 },
            garage: GarageSpec {
                side: Side::Right,
                attachment: Attachment::Attached,
                drive: Drive::Front,
                bays: 3,
                depth_m: 11,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    Front,
    Rear,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlanError {
    PairCount(Side),
    PairWidth(Side, usize),
    RoomDepth(Row),
    HallWidth,
    RoofRise,
    GarageBays,
    GarageDepth,
    BlockedDoor(Entrance),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub min: [f32; 2],
    pub max: [f32; 2],
}

impl Rect {
    pub fn between([x, y]: [f32; 2], [u, v]: [f32; 2]) -> Self {
        Self {
            min: [x.min(u), y.min(v)],
            max: [x.max(u), y.max(v)],
        }
    }

    pub fn center(self) -> [f32; 2] {
        std::array::from_fn(|i| (self.min[i] + self.max[i]) * 0.5)
    }

    pub fn union(self, other: Self) -> Self {
        Self {
            min: std::array::from_fn(|i| self.min[i].min(other.min[i])),
            max: std::array::from_fn(|i| self.max[i].max(other.max[i])),
        }
    }

    pub fn edges(self) -> [Span; 4] {
        let [x, y] = self.min;
        let [u, v] = self.max;
        [
            Span::new(Axis::X, y, x, u),
            Span::new(Axis::X, v, x, u),
            Span::new(Axis::Y, x, y, v),
            Span::new(Axis::Y, u, y, v),
        ]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Axis {
    X,
    Y,
}

/// Increasing coordinates along one wall. Axis::X runs from [low, at] to
/// [high, at]. Axis::Y runs from [at, low] to [at, high].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    pub axis: Axis,
    pub at: f32,
    pub low: f32,
    pub high: f32,
}

impl Span {
    pub fn new(axis: Axis, at: f32, low: f32, high: f32) -> Self {
        Self {
            axis,
            at,
            low,
            high,
        }
    }

    pub fn centered(axis: Axis, at: f32, mid: f32, width: f32) -> Self {
        Self::new(axis, at, mid - width * 0.5, mid + width * 0.5)
    }

    pub fn center(self) -> [f32; 2] {
        let mid = (self.low + self.high) * 0.5;
        match self.axis {
            Axis::X => [mid, self.at],
            Axis::Y => [self.at, mid],
        }
    }

    pub fn collinear(self, other: Self) -> bool {
        self.axis == other.axis && self.at == other.at
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoomId {
    pub side: Side,
    pub pair: usize,
    pub row: Row,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Room {
    pub id: RoomId,
    pub spec: RoomSpec,
    pub floor: Rect,
}

impl Room {
    /// Loveseat and coffee table in metres from the room centre, looking
    /// in from its door. Keep narrow through rooms clear. A square 4 m
    /// nook has just enough space to approach both ends of the loveseat.
    pub fn living_set(&self) -> Option<[[f32; 2]; 2]> {
        if self.spec.kind != RoomKind::Living {
            return None;
        }
        let size: [f32; 2] = std::array::from_fn(|i| self.floor.max[i] - self.floor.min[i]);
        (size == [4., 4.] || size.into_iter().all(|n| n >= 5.))
            .then_some([[0.60, 0.50], [-0.60, 0.50]])
    }

    /// Headboard pivot and the two nightstand pivots, in metres from the
    /// centre looking in from the door. Keep the narrow through rooms clear.
    pub fn bedroom_set(&self, normal: usize) -> Option<[[f32; 2]; 3]> {
        let size: [f32; 2] = std::array::from_fn(|i| self.floor.max[i] - self.floor.min[i]);
        if self.spec.kind != RoomKind::Bedroom || !size.iter().all(|&n| n >= 5.) {
            return None;
        }
        let rear = *size.get(normal)? * 0.5;
        Some([[0., rear - 0.30], [-1.32, rear - 0.55], [1.32, rear - 0.55]])
    }

    /// Fridge, double sink and cooker pivots, looking in from the door.
    /// Their origins sit at different distances from the back of the case.
    /// A four-metre wall leaves over 34 cm clear at each end of the run.
    pub fn kitchen_set(&self, normal: usize) -> Option<[[f32; 2]; 3]> {
        let size: [f32; 2] = std::array::from_fn(|i| self.floor.max[i] - self.floor.min[i]);
        if self.spec.kind != RoomKind::Kitchen || !size.iter().all(|&n| n >= 4.) {
            return None;
        }
        let rear = *size.get(normal)? * 0.5;
        Some([
            [-1.21, rear - 0.26],
            [0.08, rear - 0.36],
            [1.29, rear - 0.28],
        ])
    }

    /// Direction of travel into the room. Use the same frame for the desk
    /// and the walk-through, even if a neighbour also opens into this room.
    pub fn inward(&self, plan: &Plan) -> Option<(usize, f32)> {
        let span = plan
            .doors
            .iter()
            .find(|d| d.entrance == Entrance::Room(self.id))?
            .span;
        let axis = usize::from(span.axis == Axis::X);
        if span.at == self.floor.min[axis] {
            Some((axis, 1.))
        } else if span.at == self.floor.max[axis] {
            Some((axis, -1.))
        } else {
            None
        }
    }
}

pub fn room_heading((axis, sign): (usize, f32)) -> f32 {
    match (axis, sign > 0.) {
        (1, true) => 0.,
        (1, false) => 180.,
        (0, true) => -90.,
        _ => 90.,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entrance {
    Front(FrontDoor),
    Garden,
    Room(RoomId),
    /// The only pedestrian door for an attached garage.
    HouseSide,
    /// Second door across the path for a detached garage.
    GarageSide,
    Vehicle(u8),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Door {
    pub entrance: Entrance,
    pub span: Span,
    pub height: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bay {
    pub floor: Rect,
    /// Degrees from local +Y, positive towards -X. Cars point into the garage.
    pub heading: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Garage {
    pub floor: Rect,
    pub bays: Vec<Bay>,
    pub aisle: Rect,
    pub driveway: Rect,
    pub path: Option<Rect>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    /// Includes the driveway and front and garden landings, before setbacks.
    pub bounds: Rect,
    pub house: Rect,
    /// Open floor. Presets list the central hall, then the left and right arms.
    pub halls: Vec<Rect>,
    pub hall_finish: Finish,
    pub rooms: Vec<Room>,
    pub garage: Garage,
    pub doors: Vec<Door>,
    /// Full-height wall runs. Above each door, fill from its height to WALL_HEIGHT.
    pub walls: Vec<Span>,
    /// House and garage roof triangles, including the two ends of a gable.
    pub roof: Vec<[[f32; 3]; 3]>,
}

impl Plan {
    /// The same floor with left and right exchanged. The walls are cut again,
    /// so it equals the plan of a drawing made on the other side.
    pub fn mirrored(&self) -> Result<Self, PlanError> {
        // Zero minus zero is plus zero, whichever sign the drawing had.
        let flip = |v: f32| 0. - v;
        let rect = |r: Rect| Rect::between([flip(r.max[0]), r.min[1]], [flip(r.min[0]), r.max[1]]);
        let span = |s: Span| match s.axis {
            Axis::X => Span::new(Axis::X, s.at, flip(s.high), flip(s.low)),
            Axis::Y => Span::new(Axis::Y, flip(s.at), s.low, s.high),
        };
        let mut rooms = self.rooms.clone();
        for r in &mut rooms {
            r.floor = rect(r.floor);
        }
        let mut doors = self.doors.clone();
        for d in &mut doors {
            d.span = span(d.span);
        }
        let mut garage = self.garage.clone();
        garage.floor = rect(garage.floor);
        garage.aisle = rect(garage.aisle);
        garage.driveway = rect(garage.driveway);
        garage.path = garage.path.map(rect);
        for b in &mut garage.bays {
            b.floor = rect(b.floor);
            b.heading = flip(b.heading).rem_euclid(360.);
        }
        let house = rect(self.house);
        // An upper floor has neither the garage nor its doors.
        let below = doors.iter().any(|d| d.entrance == Entrance::HouseSide);
        let floors = std::iter::once(house)
            .chain(below.then_some(garage.floor))
            .chain(rooms.iter().map(|r| r.floor));
        let walls = cut_walls(floors, &doors)?;
        // Same faces in the same order as the roof has when it is drawn.
        let mut roof = self.roof_kind()?.faces(house);
        if self.roof.len() > roof.len() {
            roof.extend(Roof::Flat.faces(garage.floor));
        }
        Ok(Self {
            bounds: rect(self.bounds),
            house,
            halls: self.halls.iter().copied().map(rect).collect(),
            hall_finish: self.hall_finish,
            rooms,
            garage,
            doors,
            walls,
            roof,
        })
    }

    fn roof_kind(&self) -> Result<Roof, PlanError> {
        let pitched = ROOF_RISE_M.flat_map(|rise_m| [Roof::Gable { rise_m }, Roof::Hip { rise_m }]);
        std::iter::once(Roof::Flat)
            .chain(pitched)
            .find(|k| self.roof.starts_with(&k.faces(self.house)))
            .ok_or(PlanError::RoofRise)
    }

    /// The same floor without its garage, for ground no car can reach. The
    /// wall closes where its door was.
    pub fn without_garage(&self) -> Result<Self, PlanError> {
        let mut plan = self.clone();
        plan.garage = Garage::none(self.house);
        plan.doors.retain(|d| {
            !matches!(
                d.entrance,
                Entrance::HouseSide | Entrance::GarageSide | Entrance::Vehicle(_)
            )
        });
        let floors = std::iter::once(plan.house).chain(plan.rooms.iter().map(|r| r.floor));
        plan.walls = cut_walls(floors, &plan.doors)?;
        plan.roof = self.roof_kind()?.faces(plan.house);
        plan.bounds = Rect {
            min: [plan.house.min[0], plan.house.min[1] - 2.],
            max: [plan.house.max[0], plan.house.max[1] + 2.],
        };
        Ok(plan)
    }
}

impl FrontDoor {
    pub fn width(self) -> f32 {
        match self {
            Self::Pivot => 1.75,
            Self::Double => 2.5,
            Self::Sliding => 3.5,
        }
    }
}

impl RoomDoor {
    /// Width and height of the opening on a wall of length span_m.
    pub fn size(self, span_m: f32) -> (f32, f32) {
        match self {
            Self::Single => (1.5, 2.5),
            Self::Double => (2.5, 2.75),
            Self::Open => (span_m - 1., WALL_HEIGHT),
        }
    }
}

impl Design {
    pub fn guest_wing() -> Self {
        use Finish::*;
        use RoomDoor::*;
        use RoomKind::*;

        let room = |kind, finish, door| RoomSpec { kind, finish, door };
        Self {
            front_door: FrontDoor::Sliding,
            hall_width_m: 6,
            hall_finish: Terrazzo,
            front_depth_m: 6,
            rear_depth_m: 10,
            left: vec![
                RoomPair {
                    width_m: 7,
                    front: room(Kitchen, Limestone, Open),
                    rear: room(Dining, Oak, Open),
                },
                RoomPair {
                    width_m: 10,
                    front: room(Bar, Walnut, Double),
                    rear: room(Living, Terrazzo, Open),
                },
            ],
            right: vec![
                RoomPair {
                    width_m: 8,
                    front: room(Dressing, Oak, Single),
                    rear: room(Bedroom, Walnut, Double),
                },
                RoomPair {
                    width_m: 5,
                    front: room(Bathroom, Limestone, Single),
                    rear: room(Library, Oak, Double),
                },
                RoomPair {
                    width_m: 7,
                    front: room(Bathroom, Terrazzo, Single),
                    rear: room(Bedroom, Oak, Single),
                },
            ],
            roof: Roof::Gable { rise_m: 4 },
            garage: GarageSpec {
                side: Side::Left,
                attachment: Attachment::Detached,
                drive: Drive::OuterSide,
                bays: 4,
                depth_m: 12,
            },
        }
    }

    pub fn validate(&self) -> Result<(), PlanError> {
        for (side, wing) in [(Side::Left, &self.left), (Side::Right, &self.right)] {
            if !PAIRS_PER_WING.contains(&wing.len()) {
                return Err(PlanError::PairCount(side));
            }
            for (pair, spec) in wing.iter().enumerate() {
                if !PAIR_WIDTH_M.contains(&spec.width_m) {
                    return Err(PlanError::PairWidth(side, pair));
                }
            }
        }
        for (row, depth) in [
            (Row::Front, self.front_depth_m),
            (Row::Rear, self.rear_depth_m),
        ] {
            if !ROOM_DEPTH_M.contains(&depth) {
                return Err(PlanError::RoomDepth(row));
            }
        }
        if !HALL_WIDTH_M.contains(&self.hall_width_m) {
            return Err(PlanError::HallWidth);
        }
        self.roof.validate()?;
        self.garage.validate()
    }

    pub fn plan(&self) -> Result<Plan, PlanError> {
        self.validate()?;
        let half = f32::from(self.hall_width_m) * 0.5;
        let front = f32::from(self.front_depth_m);
        let rear = front + CROSS_HALL;
        let end = rear + f32::from(self.rear_depth_m);
        let hall = Rect::between([-half, 0.], [half, end]);
        let width = self.front_door.width();
        let mut doors = vec![
            Door {
                entrance: Entrance::Front(self.front_door),
                span: Span::centered(Axis::X, 0., 0., width),
                height: 3.,
            },
            Door {
                entrance: Entrance::Garden,
                span: Span::centered(Axis::X, end, 0., 3.),
                height: 3.,
            },
        ];
        let mut rooms = Vec::new();
        let mut wing = |side: Side, pairs: &[RoomPair]| {
            let start = half * side.sign();
            let mut x = start;
            for (pair, &p) in pairs.iter().enumerate() {
                let next = x + side.sign() * f32::from(p.width_m);
                for (row, spec, y, outer) in [
                    (Row::Front, p.front, front, 0.),
                    (Row::Rear, p.rear, rear, end),
                ] {
                    let id = RoomId { side, pair, row };
                    let floor = Rect::between([x, y], [next, outer]);
                    rooms.push(Room { id, spec, floor });
                    let (width, height) = spec.door.size(f32::from(p.width_m));
                    doors.push(Door {
                        entrance: Entrance::Room(id),
                        span: Span::centered(Axis::X, y, floor.center()[0], width),
                        height,
                    });
                }
                x = next;
            }
            Rect::between([start, front], [x, rear])
        };
        let left = wing(Side::Left, &self.left);
        let right = wing(Side::Right, &self.right);
        let house = hall.union(left).union(right);
        let garage = self.garage.layout(house, (front + rear) * 0.5, &mut doors);
        let landings = Rect::between([-half, -2.], [half, end + 2.]);
        let bounds = house
            .union(landings)
            .union(garage.floor)
            .union(garage.driveway);
        let floors = [house, garage.floor]
            .into_iter()
            .chain(rooms.iter().map(|r| r.floor));
        let walls = cut_walls(floors, &doors)?;
        let mut roof = self.roof.faces(house);
        roof.extend(Roof::Flat.faces(garage.floor));
        Ok(Plan {
            bounds,
            house,
            halls: vec![hall, left, right],
            hall_finish: self.hall_finish,
            rooms,
            garage,
            doors,
            walls,
            roof,
        })
    }
}

impl Garage {
    /// No bays tell the builders that there is none. Its rectangles shrink to
    /// a corner of the house.
    pub(super) fn none(house: Rect) -> Self {
        let corner = [house.max[0], house.min[1]];
        let none = Rect {
            min: corner,
            max: corner,
        };
        Self {
            floor: none,
            bays: Vec::new(),
            aisle: none,
            driveway: none,
            path: None,
        }
    }
}

impl GarageSpec {
    pub fn validate(self) -> Result<(), PlanError> {
        if !GARAGE_BAYS.contains(&self.bays) {
            return Err(PlanError::GarageBays);
        }
        if !GARAGE_DEPTH_M.contains(&self.depth_m) {
            return Err(PlanError::GarageDepth);
        }
        Ok(())
    }

    /// Call after validation with a clear, two-metre opening at hall_y.
    /// The house wall is also the attached garage's pedestrian wall.
    pub fn layout(self, house: Rect, hall_y: f32, doors: &mut Vec<Door>) -> Garage {
        let side = self.side.sign();
        let wall = match self.side {
            Side::Left => house.min[0],
            Side::Right => house.max[0],
        };
        let pedestrian = |entrance, x| Door {
            entrance,
            span: Span::centered(Axis::Y, x, hall_y, 2.),
            height: 2.5,
        };
        doors.push(pedestrian(Entrance::HouseSide, wall));
        let (inner, path) = match self.attachment {
            Attachment::Attached => (wall, None),
            Attachment::Detached => {
                let x = wall + side * DETACHED_GAP;
                doors.push(pedestrian(Entrance::GarageSide, x));
                (
                    x,
                    Some(Rect::between([wall, hall_y - 1.5], [x, hall_y + 1.5])),
                )
            }
        };

        // In garage coordinates, u runs along the doors. v runs inwards,
        // leaving a continuous aisle behind every car, including the first.
        let width = f32::from(self.bays) * BAY_WIDTH;
        let depth = f32::from(self.depth_m);
        let at = |u, v| match self.drive {
            Drive::Front => [inner + side * u, hall_y + AISLE * 0.5 - depth + v],
            Drive::OuterSide => [inner + side * (depth - v), hall_y - BAY_WIDTH * 0.5 + u],
        };
        let mut bays = Vec::new();
        for i in 0..self.bays {
            let u = f32::from(i) * BAY_WIDTH;
            let [x, y] = at(u + BAY_WIDTH * 0.5, 0.);
            let (span, heading) = match self.drive {
                Drive::Front => (Span::centered(Axis::X, y, x, 3.5), 0.),
                Drive::OuterSide => (Span::centered(Axis::Y, x, y, 3.5), 180. - side * 90.),
            };
            doors.push(Door {
                entrance: Entrance::Vehicle(i),
                span,
                height: 3.25,
            });
            bays.push(Bay {
                floor: Rect::between(at(u, 0.), at(u + BAY_WIDTH, depth - AISLE)),
                heading,
            });
        }
        Garage {
            floor: Rect::between(at(0., 0.), at(width, depth)),
            bays,
            aisle: Rect::between(at(0., depth - AISLE), at(width, depth)),
            driveway: Rect::between(at(0., -APPROACH), at(width, 0.)),
            path,
        }
    }
}

/// Shared room partitions and a partly attached garage must each produce
/// just one wall. Use the same snapped coordinates for both faces of a wall.
pub fn cut_walls(
    floors: impl IntoIterator<Item = Rect>,
    doors: &[Door],
) -> Result<Vec<Span>, PlanError> {
    let mut edges: Vec<_> = floors.into_iter().flat_map(Rect::edges).collect();
    edges.sort_by(|a, b| {
        a.axis.cmp(&b.axis).then_with(|| {
            // Mirroring can introduce -0.0 on the same wall as +0.0.
            if a.at == b.at {
                a.low.total_cmp(&b.low)
            } else {
                a.at.total_cmp(&b.at)
            }
        })
    });
    let mut walls: Vec<Span> = Vec::new();
    for edge in edges {
        if let Some(prev) = walls.last_mut()
            && edge.collinear(*prev)
            && edge.low <= prev.high
        {
            prev.high = prev.high.max(edge.high);
        } else {
            walls.push(edge);
        }
    }

    for door in doors {
        let cut = door.span;
        let Some(index) = walls.iter().position(|wall| {
            wall.collinear(cut)
                && wall.low <= cut.low
                && cut.low < cut.high
                && cut.high <= wall.high
                && door.height > 0.
                && door.height <= WALL_HEIGHT
        }) else {
            return Err(PlanError::BlockedDoor(door.entrance));
        };
        let wall = walls.swap_remove(index);
        if wall.low < cut.low {
            walls.push(Span {
                high: cut.low,
                ..wall
            });
        }
        if cut.high < wall.high {
            walls.push(Span {
                low: cut.high,
                ..wall
            });
        }
    }
    Ok(walls)
}

impl Roof {
    pub fn validate(self) -> Result<(), PlanError> {
        if let Roof::Gable { rise_m } | Roof::Hip { rise_m } = self
            && !ROOF_RISE_M.contains(&rise_m)
        {
            return Err(PlanError::RoofRise);
        }
        Ok(())
    }

    /// Vertices wind outwards. The ridge follows the longer side. A square
    /// hip roof has one peak and needs only four triangles.
    pub fn faces(self, floor: Rect) -> Vec<[[f32; 3]; 3]> {
        let [x, y] = floor.min;
        let [u, v] = floor.max;
        let z = WALL_HEIGHT;
        let mut corners = [[x, y, z], [u, y, z], [u, v, z], [x, v, z]];
        let width = u - x;
        let depth = v - y;
        let (rise, inset) = match self {
            Roof::Flat => {
                let [a, b, c, d] = corners;
                return vec![[a, b, c], [c, d, a]];
            }
            Roof::Gable { rise_m } => (rise_m, 0.),
            Roof::Hip { rise_m } => (rise_m, width.min(depth) * 0.5),
        };
        let top = z + f32::from(rise);
        let [cx, cy] = floor.center();
        let (p, q) = if width >= depth {
            ([x + inset, cy, top], [u - inset, cy, top])
        } else {
            corners.rotate_left(1);
            ([cx, y + inset, top], [cx, v - inset, top])
        };
        let [a, b, c, d] = corners;
        let mut faces = vec![[a, b, q], [b, c, q], [c, d, p], [d, a, p]];
        if p != q {
            faces.extend([[a, q, p], [c, p, q]]);
        }
        faces
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bedroom_anchors_follow_the_rear_wall_when_the_entrance_turns() {
        let mut room = Design::default().plan().unwrap().rooms[0];
        room.floor = Rect::between([-8., 4.], [-2., 9.]);
        assert!(room.bedroom_set(0).is_none());
        room.spec.kind = RoomKind::Bedroom;
        for (axis, rear) in [(0, 3.), (1, 2.5)] {
            let [bed, left, right] = room.bedroom_set(axis).unwrap();
            assert_eq!(bed, [0., rear - 0.30]);
            assert_eq!(left, [-1.32, rear - 0.55]);
            assert_eq!(right, [1.32, rear - 0.55]);
        }
        assert!(room.bedroom_set(2).is_none());
        room.floor.max[1] -= 0.5;
        assert!((0..2).all(|i| room.bedroom_set(i).is_none()));
    }

    #[test]
    fn kitchen_anchors_follow_the_depth_and_keep_the_sink_between_appliances() {
        let mut room = Design::default().plan().unwrap().rooms[0];
        room.floor = Rect::between([4., 7.], [9., 11.]);
        assert!(room.kitchen_set(0).is_none());
        room.spec.kind = RoomKind::Kitchen;
        for (axis, rear) in [(0, 2.5), (1, 2.)] {
            let [fridge, sink, range] = room.kitchen_set(axis).unwrap();
            assert_eq!(fridge, [-1.21, rear - 0.26]);
            assert_eq!(sink, [0.08, rear - 0.36]);
            assert_eq!(range, [1.29, rear - 0.28]);
        }
        assert!(room.kitchen_set(2).is_none());
        room.floor.max[1] -= 0.5;
        assert!((0..2).all(|axis| room.kitchen_set(axis).is_none()));
    }

    fn overlaps(a: Rect, b: Rect) -> bool {
        (0..2).all(|i| a.min[i] < b.max[i] && b.min[i] < a.max[i])
    }

    fn area(r: Rect) -> f32 {
        (r.max[0] - r.min[0]) * (r.max[1] - r.min[1])
    }

    fn tiled(floor: Rect, parts: impl Iterator<Item = Rect>) {
        let parts: Vec<_> = parts.collect();
        for (i, &part) in parts.iter().enumerate() {
            assert_eq!(floor.union(part), floor);
            assert!((0..2).all(|j| part.min[j] < part.max[j]));
            assert!(parts[..i].iter().all(|&other| !overlaps(part, other)));
        }
        assert_eq!(parts.into_iter().map(area).sum::<f32>(), area(floor));
    }

    fn check_route(plan: &Plan, points: &[[f32; 2]], radius: f32) {
        for path in points.windows(2) {
            assert!(path[0][0] == path[1][0] || path[0][1] == path[1][1]);
            let mut sweep = Rect::between(path[0], path[1]);
            sweep.min = sweep.min.map(|v| v - radius);
            sweep.max = sweep.max.map(|v| v + radius);
            assert_eq!(plan.bounds.union(sweep), plan.bounds);
            for wall in &plan.walls {
                let hits = match wall.axis {
                    Axis::X => Rect::between([wall.low, wall.at], [wall.high, wall.at]),
                    Axis::Y => Rect::between([wall.at, wall.low], [wall.at, wall.high]),
                };
                assert!(!overlaps(sweep, hits), "{path:?} blocked by {wall:?}");
            }
        }
    }

    fn check_house(d: &Design) {
        let p = d.plan().unwrap();
        assert_eq!(p, d.plan().unwrap());
        tiled(
            p.house,
            p.rooms
                .iter()
                .map(|r| r.floor)
                .chain(p.halls.iter().copied()),
        );
        assert_eq!(p.rooms.len(), 2 * (d.left.len() + d.right.len()));
        let y = p.halls[1].center()[1];
        check_route(&p, &[[0., -1.], [0., p.house.max[1] + 1.]], 0.45);
        for room in &p.rooms {
            let [x, cy] = room.floor.center();
            let door = p
                .doors
                .iter()
                .find(|d| d.entrance == Entrance::Room(room.id))
                .unwrap();
            assert_eq!(door.span.center()[0], x);
            check_route(&p, &[[0., y], [x, y], [x, cy]], 0.45);
            // Each room is fully enclosed except for its own entrance.
            for edge in room.floor.edges() {
                let covered: f32 = p
                    .walls
                    .iter()
                    .chain([&door.span])
                    .filter(|s| s.collinear(edge))
                    .map(|s| (edge.high.min(s.high) - edge.low.max(s.low)).max(0.))
                    .sum();
                assert_eq!(covered, edge.high - edge.low);
            }
        }
    }

    #[test]
    fn two_editable_layouts_have_open_routes_and_complete_partitions() {
        let first = Design::default();
        let second = Design::guest_wing();
        assert_eq!(first.plan().unwrap().rooms.len(), 8);
        assert_eq!(second.plan().unwrap().rooms.len(), 10);
        for mut design in [first, second] {
            check_house(&design);
            design.left.swap(0, 1);
            design.left[0].front = RoomSpec {
                kind: RoomKind::Vault,
                finish: Finish::Oak,
                door: RoomDoor::Double,
            };
            design.left[0].width_m = 11;
            design.rear_depth_m = 7;
            let plan = design.plan().unwrap();
            assert_eq!(plan.rooms[0].spec, design.left[0].front);
            assert_eq!(plan.rooms[1].spec, design.left[0].rear);
            assert_eq!(area(plan.rooms[1].floor), 77.);
            check_house(&design);
        }
    }

    #[test]
    fn smallest_and_largest_wings_allow_every_front_door() {
        for front_door in [FrontDoor::Pivot, FrontDoor::Double, FrontDoor::Sliding] {
            for n in PAIRS_PER_WING {
                for m in PAIRS_PER_WING {
                    for (width, depth, hall) in [(5, 12, 4), (12, 5, 8)] {
                        let mut d = Design {
                            front_door,
                            hall_width_m: hall,
                            front_depth_m: depth,
                            rear_depth_m: depth,
                            ..Design::default()
                        };
                        d.left = vec![
                            RoomPair {
                                width_m: width,
                                ..d.left[0]
                            };
                            n
                        ];
                        d.right = vec![
                            RoomPair {
                                width_m: width,
                                ..d.right[0]
                            };
                            m
                        ];
                        let front = d.plan().unwrap().doors[0];
                        assert_eq!(front.span.center(), [0., 0.]);
                        assert_eq!(front.span.high - front.span.low, front_door.width());
                        check_house(&d);
                    }
                }
            }
        }
    }

    fn check_garage(d: &Design) {
        let plan = d.plan().unwrap();
        let g = &plan.garage;
        let spec = d.garage;
        assert_eq!(g.bays.len(), usize::from(spec.bays));
        tiled(g.floor, g.bays.iter().map(|b| b.floor).chain([g.aisle]));
        assert!(!overlaps(g.floor, plan.house));
        assert!(!overlaps(g.driveway, plan.house) && !overlaps(g.driveway, g.floor));
        assert_eq!(g.path.is_some(), spec.attachment == Attachment::Detached);
        if let Some(path) = g.path {
            assert!(!overlaps(path, plan.house) && !overlaps(path, g.floor));
            assert!(!overlaps(path, g.driveway));
        }
        let hall_y = plan.halls[1].center()[1];
        let aisle_x = g.aisle.center()[0];
        check_route(&plan, &[[0., hall_y], [aisle_x, hall_y]], 0.45);
        for (i, bay) in g.bays.iter().enumerate() {
            let [x, y] = bay.floor.center();
            let spot = plan
                .doors
                .iter()
                .find(|d| d.entrance == Entrance::Vehicle(i as u8))
                .unwrap();
            let [dx, dy] = spot.span.center();
            let (start, aisle_end, heading) = match spec.drive {
                Drive::Front => {
                    assert_eq!(dx, x);
                    ([x, dy - 5.], [x, hall_y], 0.)
                }
                Drive::OuterSide => {
                    assert_eq!(dy, y);
                    let (outward, heading) = if spec.side == Side::Left {
                        (-5., 270.)
                    } else {
                        (5., 90.)
                    };
                    ([dx + outward, y], [aisle_x, y], heading)
                }
            };
            assert_eq!(bay.heading, heading);
            assert!((0..2).all(|i| g.driveway.min[i] < start[i] && start[i] < g.driveway.max[i]));
            assert!((0..2).all(|i| g.aisle.min[i] < aisle_end[i] && aisle_end[i] < g.aisle.max[i]));
            check_route(&plan, &[start, [x, y]], 1.5);
            check_route(&plan, &[[aisle_x, hall_y], aisle_end], 0.45);
        }
    }

    #[test]
    fn all_bays_have_clear_vehicle_and_pedestrian_approaches() {
        for side in [Side::Left, Side::Right] {
            for drive in [Drive::Front, Drive::OuterSide] {
                for attachment in [Attachment::Attached, Attachment::Detached] {
                    for bays in GARAGE_BAYS {
                        for depth_m in GARAGE_DEPTH_M {
                            let garage = GarageSpec {
                                side,
                                drive,
                                attachment,
                                bays,
                                depth_m,
                            };
                            check_garage(&Design {
                                garage,
                                front_depth_m: 5,
                                ..Design::default()
                            });
                            check_garage(&Design {
                                garage,
                                front_depth_m: 12,
                                ..Design::guest_wing()
                            });
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn roof_triangles_cover_each_footprint_and_close_the_gable() {
        for corner in [[30., 20.], [20., 30.], [20., 20.]] {
            let rect = Rect::between([0.; 2], corner);
            for roof in [
                Roof::Flat,
                Roof::Hip { rise_m: 2 },
                Roof::Gable { rise_m: 4 },
            ] {
                let mut projected = 0.;
                let mut ends = 0;
                let mut peak = WALL_HEIGHT;
                for [a, b, c] in roof.faces(rect) {
                    let signed = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
                    assert!(signed >= 0.);
                    projected += signed * 0.5;
                    if signed == 0. {
                        ends += 1;
                    }
                    for v in [a, b, c] {
                        assert!(v[2] >= WALL_HEIGHT);
                        peak = peak.max(v[2]);
                    }
                }
                assert_eq!(projected, area(rect));
                assert_eq!(
                    ends,
                    if matches!(roof, Roof::Gable { .. }) {
                        2
                    } else {
                        0
                    }
                );
                assert_eq!(
                    peak,
                    WALL_HEIGHT
                        + match roof {
                            Roof::Flat => 0.,
                            Roof::Hip { .. } => 2.,
                            Roof::Gable { .. } => 4.,
                        }
                );
            }
        }
    }

    #[test]
    fn invalid_dimensions_fail_before_layout() {
        let rejects = |edit: fn(&mut Design), reason| {
            let mut d = Design::default();
            edit(&mut d);
            assert_eq!(d.plan(), Err(reason));
        };
        rejects(|d| d.right.clear(), PlanError::PairCount(Side::Right));
        rejects(
            |d| d.left.resize(4, d.left[0]),
            PlanError::PairCount(Side::Left),
        );
        rejects(
            |d| d.left[0].width_m = 4,
            PlanError::PairWidth(Side::Left, 0),
        );
        rejects(
            |d| d.right[1].width_m = 13,
            PlanError::PairWidth(Side::Right, 1),
        );
        rejects(|d| d.front_depth_m = 0, PlanError::RoomDepth(Row::Front));
        rejects(|d| d.rear_depth_m = 255, PlanError::RoomDepth(Row::Rear));
        rejects(|d| d.hall_width_m = 3, PlanError::HallWidth);
        rejects(|d| d.roof = Roof::Hip { rise_m: 0 }, PlanError::RoofRise);
        rejects(|d| d.roof = Roof::Gable { rise_m: 6 }, PlanError::RoofRise);
        rejects(|d| d.garage.bays = 0, PlanError::GarageBays);
        rejects(|d| d.garage.bays = 9, PlanError::GarageBays);
        rejects(|d| d.garage.depth_m = 9, PlanError::GarageDepth);
        rejects(|d| d.garage.depth_m = 17, PlanError::GarageDepth);
    }

    #[test]
    fn shared_walls_get_one_cut_and_refuse_bad_openings() {
        let left = Rect::between([-0., 5.], [6., 8.]);
        let right = Rect::between([0., 0.], [6., 3.]);
        assert_eq!(cut_walls([left, right], &[]).unwrap().len(), 8);
        let floors = [
            Rect::between([0., 0.], [10., 10.]),
            Rect::between([10., 3.], [18., 19.]),
        ];
        let door = Door {
            entrance: Entrance::HouseSide,
            span: Span::centered(Axis::Y, 10., 5., 2.),
            height: 2.5,
        };
        let edges = cut_walls(floors, &[door]).unwrap();
        let shared: Vec<_> = edges.iter().filter(|s| s.collinear(door.span)).collect();
        assert_eq!(shared.len(), 2);
        assert_eq!((shared[0].low, shared[0].high), (0., 4.));
        assert_eq!((shared[1].low, shared[1].high), (6., 19.));
        let blocked = Err(PlanError::BlockedDoor(door.entrance));
        assert_eq!(cut_walls(floors, &[door, door]), blocked);
        assert_eq!(cut_walls(floors, &[Door { height: 5., ..door }]), blocked);
        assert_eq!(
            cut_walls(
                floors,
                &[Door {
                    span: Span::centered(Axis::Y, 9., 5., 2.),
                    ..door
                }]
            ),
            blocked
        );
    }
}
