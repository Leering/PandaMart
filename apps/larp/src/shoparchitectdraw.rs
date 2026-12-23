//! Controller editing in house coordinates. Pausing over a valid edit can
//! preview its model, but only Apply may change the drawing and its history.
use super::super::mansionplan::{edit::*, *};
use super::super::mansiontrial::{
    Blocked, Collection, Ends, FitIssue, fit_checker, floor_of, hangs_art, likely, materials,
    offered, picks,
};
use larp_hle::settings::shop::furniture::{Input, Prompt};

#[derive(Debug, PartialEq)]
pub(super) enum Action {
    Stay,
    Exit,
    Undo,
    Redo,
    Apply(Layout),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Tool {
    Move,
    Resize,
    Type,
    Finish,
    Wall,
    Opening,
    Offset,
    Style,
    Collection,
    Furniture,
    Feature,
    Delete,
}

pub(super) const TOOLS: &[Tool] = &[
    Tool::Move,
    Tool::Resize,
    Tool::Type,
    Tool::Finish,
    Tool::Wall,
    Tool::Opening,
    Tool::Offset,
    Tool::Style,
    Tool::Collection,
    Tool::Furniture,
    Tool::Feature,
    Tool::Delete,
];
/// The tools for this room. Most types have one good set of furniture, so
/// there is nothing to choose.
fn tools(kind: RoomKind) -> Vec<Tool> {
    let has = |t: &Tool| *t != Tool::Collection || !offered(kind).is_empty();
    TOOLS.iter().copied().filter(has).collect()
}

/// Style of a room, which is the one of the house without its own.
fn style_of(house: &HouseChoice, p: &Placement) -> Style {
    p.choice.style.or(house.style).unwrap_or_default()
}

pub(super) fn set_title(main: &str) -> String {
    format!("Furniture set  ·  {main}")
}

/// A room which became a kitchen forgets its sofa, and every other one the
/// dark dining table.
pub(super) fn forget(p: &mut Placement) {
    let kind = p.room.spec.kind;
    if offered(kind).is_empty() || p.choice.second && kind != RoomKind::Dining {
        (p.choice.collection, p.choice.second) = (None, false);
    }
}

fn sides(p: &Placement) -> [f32; 2] {
    let r = p.room.floor;
    [r.max[0] - r.min[0], r.max[1] - r.min[1]]
}

/// The main piece of a room and whose furniture that is.
fn collection_words(house: &HouseChoice, p: &Placement) -> (&'static str, String) {
    let (style, kind) = (style_of(house, p), p.room.spec.kind);
    let pick = (p.choice.collection, p.choice.second);
    let main = likely(kind, style, pick, p.choice.furniture, sides(p));
    let from = match p.choice.collection {
        None => format!(
            "From the style, {}.",
            style_label(Some(style)).to_lowercase()
        ),
        Some(c) => format!("{} set. Walls and lamps stay.", style_label(Some(c.0))),
    };
    (main, from)
}

pub(super) const KINDS: &[RoomKind] = {
    use RoomKind::*;
    &[
        Living, Dining, Kitchen, Bedroom, Bathroom, Dressing, Study, Library, Cinema, Gym, Bar,
        Vault, Aquarium, Empty,
    ]
};

pub(super) const STYLES: &[Option<Style>] = &[
    None,
    Some(Style::WarmModern),
    Some(Style::LightMarble),
    Some(Style::DarkClub),
    Some(Style::Classic),
];

pub(super) fn style_label(style: Option<Style>) -> &'static str {
    match style {
        None => "Auto",
        Some(Style::WarmModern) => "Warm modern",
        Some(Style::LightMarble) => "Light marble",
        Some(Style::DarkClub) => "Dark club",
        Some(Style::Classic) => "Classic",
    }
}

/// A house without a style of its own has the first one.
pub(super) fn house_label(style: Option<Style>) -> &'static str {
    style_label(Some(style.unwrap_or_default()))
}

/// Floors to choose from, which are the ones the builder has.
pub(super) const GROUNDS: &[Option<Material>] =
    &[None, Some(Material::Marble), Some(Material::Stone)];

pub(super) fn floor_label(floor: Option<Material>) -> &'static str {
    match floor {
        None => "From the style",
        Some(Material::Marble) => "Marble",
        Some(Material::Stone) => "Stone",
    }
}

pub(super) const MOODS: &[Option<Mood>] = &[
    None,
    Some(Mood::Warm),
    Some(Mood::Neutral),
    Some(Mood::Bright),
];

pub(super) fn mood_label(light: Option<Mood>) -> &'static str {
    match light {
        None => "From the style",
        Some(Mood::Warm) => "Warm",
        Some(Mood::Neutral) => "Neutral",
        Some(Mood::Bright) => "Bright",
    }
}

pub(super) const GARDENS: &[Option<Garden>] = &[
    None,
    Some(Garden::Sunbeds),
    Some(Garden::Fountain),
    Some(Garden::HotTub),
    Some(Garden::Bare),
];

/// Name of a garden and what stands there.
pub(super) fn garden_words(garden: Option<Garden>) -> (&'static str, &'static str) {
    match garden {
        None => ("Automatic", "Hedges and 2 sunbeds, if pieces are left."),
        Some(Garden::Sunbeds) => ("Sunbeds", "4 of them, or 2 on a short terrace, and hedges."),
        Some(Garden::Fountain) => ("Fountain", "Beside the garden door, and hedges."),
        Some(Garden::HotTub) => ("Hot tub", "Beside the garden door, and hedges."),
        Some(Garden::Bare) => ("None", "The terraces stay empty."),
    }
}

/// The choice for the floor of a room, and what the room gets by it.
fn floor_words(house: &HouseChoice, p: &Placement) -> (&'static str, String) {
    let floor = floor_label(Some(floor_of(house, p))).to_lowercase();
    match (p.choice.floor, p.choice.style, house.floor) {
        (Some(_), ..) => (
            floor_label(p.choice.floor),
            "This floor stays when the style changes.".into(),
        ),
        (None, None, Some(_)) => ("As in the hall", format!("The hall has a {floor} floor.")),
        _ => (
            floor_label(None),
            format!("The style gives this room a {floor} floor."),
        ),
    }
}

/// What the builder uses for a style, under a floor which the player chose.
pub(super) fn style_note(style: Style, floor: Option<Material>) -> String {
    let [walls, floors] = materials(style, floor);
    let more = match style {
        Style::WarmModern => "  ·  Warm light",
        Style::Classic => "  ·  Classic furniture",
        Style::LightMarble | Style::DarkClub => "",
    };
    format!("{walls}  ·  {floors}{more}")
}

/// Outside walls by their place in `Layout::windows`.
const FACES: [&str; 4] = ["Street", "Garden", "Left", "Right"];
/// The same walls as edges of a room.
const EDGES: [Edge; 4] = [Edge::Front, Edge::Rear, Edge::Left, Edge::Right];
/// The same walls clockwise around the drawing.
const ROUND: &[usize] = &[0, 2, 1, 3];

pub(super) fn other_windows(amount: Windows, delta: i32) -> Windows {
    const AMOUNTS: &[Windows] = &[Windows::Auto, Windows::None, Windows::Some, Windows::Most];
    cycle(AMOUNTS, amount, delta)
}

fn windows_label(amount: Windows) -> &'static str {
    match amount {
        Windows::Auto => "Auto",
        Windows::None => "None",
        Windows::Some => "Some",
        Windows::Most => "Most",
    }
}

const GLASS_FIRST: &str = "Windows are set to Most there. Glass goes first.";

fn windows_note(amount: Windows) -> &'static str {
    match amount {
        Windows::Auto => "Glass where the rooms behind it suit windows.",
        Windows::None => "This wall stays closed.",
        Windows::Some => "A few windows with stone between them.",
        Windows::Most => "As much glass as the wall can hold.",
    }
}

fn furniture_label(amount: Furniture) -> &'static str {
    match amount {
        Furniture::Auto => "Auto",
        Furniture::Small => "Small",
        Furniture::Full => "Full",
        Furniture::None => "None",
    }
}

fn furniture_note(amount: Furniture, kind: RoomKind) -> &'static str {
    match (amount, kind) {
        (Furniture::None, _) => "This room stays empty.",
        (Furniture::Auto, RoomKind::Empty) => "An empty room stays empty.",
        (Furniture::Small, RoomKind::Empty) => "A small gallery.",
        (Furniture::Full, RoomKind::Empty) => "A gallery.",
        (Furniture::Auto, _) => "The full set, or a small one in a tight room.",
        (Furniture::Small, _) => "A few pieces and more open floor.",
        (Furniture::Full, _) => "The full set, even where it gets tight.",
    }
}

fn feature_label(feature: Feature) -> String {
    match feature {
        Feature::Auto => "Auto".into(),
        Feature::On(edge) => format!("{edge:?}"),
        Feature::Off => "Off".into(),
    }
}

/// The amounts of furniture which differ in a room of this type.
fn amounts(kind: RoomKind) -> &'static [Furniture] {
    use Furniture::*;
    match kind {
        // It is empty without a choice.
        RoomKind::Empty => &[Auto, Small, Full],
        _ => &[Auto, Small, Full, None],
    }
}

fn is_furnished(p: &Placement) -> bool {
    match p.choice.furniture {
        Furniture::None => false,
        Furniture::Auto => p.room.spec.kind != RoomKind::Empty,
        Furniture::Small | Furniture::Full => true,
    }
}

/// The places which the main piece of this room can take.
fn features(p: &Placement) -> &'static [Feature] {
    const ALL: &[Feature] = &[
        Feature::Auto,
        Feature::On(Edge::Front),
        Feature::On(Edge::Right),
        Feature::On(Edge::Rear),
        Feature::On(Edge::Left),
        Feature::Off,
    ];
    let kind = p.room.spec.kind;
    if !is_furnished(p) {
        &ALL[..1]
    } else if kind == RoomKind::Aquarium {
        // The tank always faces the door.
        &[Feature::Auto, Feature::Off]
    } else if hangs_art(kind) {
        ALL
    } else {
        &ALL[..ALL.len() - 1]
    }
}

/// The choices of a room as they are built. One from before its type changed
/// may do nothing now.
fn in_force(p: &Placement) -> (Furniture, Feature) {
    let (amount, feature) = (p.choice.furniture, p.choice.feature);
    (
        Some(amount)
            .filter(|a| amounts(p.room.spec.kind).contains(a))
            .unwrap_or_default(),
        Some(feature)
            .filter(|f| features(p).contains(f))
            .unwrap_or_default(),
    )
}

/// The outside wall, by its place in `Layout::windows`, which the player chose
/// for the cases, the sideboard or the units of a room.
fn chosen_wall(house: Rect, p: &Placement) -> Option<usize> {
    let (amount, Feature::On(edge)) = in_force(p) else {
        return None;
    };
    let kinds = [RoomKind::Library, RoomKind::Dining, RoomKind::Kitchen];
    if amount == Furniture::None || !kinds.contains(&p.room.spec.kind) {
        return None;
    }
    let gap = edge.wall(p.room.floor).at - edge.wall(house).at;
    let wall = EDGES.iter().position(|e| *e == edge);
    wall.filter(|_| gap.abs() < 0.01)
}

/// The most glass takes a wall from the furniture which the player sent there.
/// The desk says so as soon as both are chosen, whichever came first.
fn taken_note(layout: &Layout, wall: usize) -> Option<String> {
    if layout.windows[wall] != Windows::Most {
        return None;
    }
    let rooms = layout.rooms.iter();
    let mut there = rooms.filter(|p| chosen_wall(layout.house, p) == Some(wall));
    let first = room_label(there.next()?.room.spec.kind);
    Some(match there.count() {
        0 => format!("{first} furniture moves to another wall."),
        n => format!("Furniture of {} rooms moves to other walls.", n + 1),
    })
}

fn feature_note(p: &Placement) -> &'static str {
    match (in_force(p).1, p.room.spec.kind) {
        _ if !is_furnished(p) => "This room has no furniture to place.",
        (Feature::Auto, RoomKind::Aquarium) => "The tank faces the door.",
        (Feature::Auto, _) => "The main piece takes the wall that fits it best.",
        (Feature::On(_), _) => "The main piece goes on this wall.",
        (Feature::Off, RoomKind::Aquarium) => "The tank stands on a table instead.",
        (Feature::Off, RoomKind::Cinema) => "Only the screen hangs on a wall.",
        (Feature::Off, _) => "The walls of this room stay bare.",
    }
}

#[derive(Clone, Copy, Debug)]
enum Mode {
    Browse,
    Presets(usize, Placement),
    Position(usize, Placement),
    Draw([f32; 2], RoomKind, Option<Edge>),
    Edit(usize, Placement, Tool),
    Move(usize, Placement),
    Copy(usize, Placement),
    Resize(usize, Placement, usize),
    Delete(usize),
    /// Windows of an outside wall, by its place in `Layout::windows`.
    Walls(usize),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Change {
    Draw(Rect, RoomKind, Option<Edge>),
    Place(usize, Placement),
    Copy(Placement),
    Delete(usize),
}

pub(super) type Check<T> = fn(&Layout) -> Result<T, LayoutError>;

/// The plan of a floor whose doors stay open. The walls are thicker than
/// their lines, so they need more space beside a door than `Layout::plan`
/// asks. The house refuses such a floor as a whole.
pub(super) fn sound(layout: &Layout) -> Result<Plan, LayoutError> {
    let plan = layout.plan()?;
    match walls::panels(&plan) {
        Err(walls::WallError::BlockedDoor(door)) => Err(LayoutError::DoorSpace(door)),
        _ => Ok(plan),
    }
}

/// What a change to this floor has to pass. A drawing from before that rule
/// can still be changed everywhere, one step after the other.
pub(super) fn rule(layout: &Layout) -> Check<Plan> {
    match layout.plan().is_ok() && sound(layout).is_err() {
        true => Layout::plan,
        false => sound,
    }
}

impl Change {
    /// Both change the look of one room between the same walls.
    pub(super) fn same_walls(&self, other: &Self) -> bool {
        let bare = |c: &Self| match *c {
            Self::Place(i, mut p) => {
                p.choice = RoomChoice::default();
                Some((i, p))
            }
            _ => None,
        };
        bare(self).is_some() && bare(self) == bare(other)
    }

    /// Use exactly the same access and auto-door choices as Apply, once
    /// the user pauses. No mutation of the current drawing or its history.
    pub(super) fn plan(self, layout: &Layout) -> Result<Plan, LayoutError> {
        self.proposal(layout).map(|(_, plan)| plan)
    }

    /// The drawing with this change, and its plan.
    pub(super) fn proposal(self, layout: &Layout) -> Result<(Layout, Plan), LayoutError> {
        self.checked(layout, rule(layout))
    }

    fn checked<T>(self, layout: &Layout, check: Check<T>) -> Result<(Layout, T), LayoutError> {
        let mut next = layout.clone();
        let detail = match self {
            Self::Draw(floor, kind, edge) => add_room(&mut next, floor, kind, edge, check)?,
            Self::Place(i, p) => {
                next.rooms[i] = p;
                check(&next)?
            }
            Self::Copy(p) => {
                next.rooms.push(p);
                check(&next)?
            }
            Self::Delete(i) => {
                next.rooms.remove(i);
                check(&next)?
            }
        };
        Ok((next, detail))
    }
}

#[derive(Clone, Debug)]
struct ResizeAdvice {
    source: Change,
    corner: Option<[f32; 2]>,
    due: u64,
    next: usize,
    step: Option<&'static str>,
}

#[derive(Clone, Debug, Default)]
struct StairAdvice {
    source: Option<(usize, RoomId)>,
    // A stationary cursor on clear space or an unrelated room must not
    // keep scanning all the rooms. Any Browse input or plan change wakes it.
    browse_idle: bool,
    due: u64,
    next: usize,
    step: Option<&'static str>,
    outline: Option<Rect>,
}

// Never show the reserve for another room, another floor, or a generic
// clearance problem that happens to be near the selection.
fn blocks_room(failure: Blocked, level: usize, room: RoomId) -> bool {
    failure.level == level && failure.room() == Some(room)
}

// A single outline cannot represent a pair of flights on a middle floor.
fn single(ends: Ends) -> Option<Rect> {
    match (ends.up, ends.down) {
        (Some(end), None) | (None, Some(end)) => Some(end),
        _ => None,
    }
}

// A recommendation must leave the selected room furnished and avoid
// creating any new omissions in a neighbouring room.
fn keeps_furniture(plan: &Plan, index: usize, committed: &[Option<FitIssue>]) -> bool {
    let check = fit_checker(plan);
    let selected = &plan.rooms[index];
    check(selected).is_none()
        && !plan.rooms.iter().enumerate().any(|(i, room)| {
            i != index
                && check(room).is_some_and(|issue| {
                    issue == FitIssue::Door(Entrance::Room(selected.id))
                        || committed.get(i) != Some(&Some(issue))
                })
        })
}

#[derive(Clone, Debug)]
pub(super) struct Drawing {
    at: [f32; 2],
    mode: Mode,
    warning: Option<&'static str>,
    blocked: Option<&'static str>,
    // Informational only. A clear room can be placed without its furniture.
    omitted: Option<(RoomKind, FitIssue)>,
    // Refresh only when the committed floor changes. During Browse the
    // cursor can cross the same room at frame rate, including after reload.
    committed_fit: Vec<Option<FitIssue>>,
    advice: Option<ResizeAdvice>,
    stairs: StairAdvice,
    // Full access validation can choose a different doorway from the
    // quick geometry pass. Only display the one used by the settled model.
    new_door: Option<[f32; 2]>,
    // A layout can pass geometry checks but exceed the model's prop budget.
    pending: Option<(Mode, [f32; 2])>,
    stick_held: bool,
}

fn cycle<T: Copy + PartialEq>(choices: &[T], value: T, delta: i32) -> T {
    let i = choices.iter().position(|v| *v == value).unwrap_or(0);
    choices[(i as i64 + i64::from(delta)).rem_euclid(choices.len() as i64) as usize]
}

pub(super) fn error(e: LayoutError) -> &'static str {
    match e {
        LayoutError::RoomSize(_) => "Make both sides at least 3 m long.",
        LayoutError::Landing => "Keep the front hall clear for the stairs.",
        LayoutError::RoomLimit => "All 16 rooms are in use. Remove a room first.",
        LayoutError::Overlap(..) => "Rooms can share walls. Keep their floors separate.",
        LayoutError::Outside(_) => "Keep the room inside the house.",
        LayoutError::DoorSpace(entrance)
        | LayoutError::Structure(PlanError::BlockedDoor(entrance)) => match entrance {
            Entrance::Front(_) => "Keep the front entrance clear. Move the wall.",
            Entrance::Garden => "Keep the garden entrance clear. Move the wall.",
            Entrance::HouseSide | Entrance::GarageSide | Entrance::Vehicle(_) => {
                "Leave room for the garage entrance."
            }
            Entrance::Room(_) => "Choose a clear interior wall or shift the doorway.",
        },
        LayoutError::NoPath(_) | LayoutError::UnreachableFloor => {
            "Keep a clear route from the front door to every space."
        }
        _ => "This layout does not fit. Try another position.",
    }
}

fn free_room_id(layout: &Layout, floor: Rect) -> RoomId {
    // Allocate a free identity even after a deletion or a move across the hall.
    let [x, y] = floor.center();
    let [cx, cy] = layout.house.center();
    let mut id = RoomId {
        side: if x < cx { Side::Left } else { Side::Right },
        row: if y < cy { Row::Front } else { Row::Rear },
        pair: 0,
    };
    while layout.rooms.iter().any(|r| r.room.id == id) {
        id.pair += 1;
    }
    id
}

fn new_room(layout: &Layout, floor: Rect, kind: RoomKind) -> Placement {
    let id = free_room_id(layout, floor);
    Placement {
        room: Room {
            id,
            floor,
            spec: RoomSpec {
                kind,
                finish: Finish::Oak,
                door: RoomDoor::Single,
            },
        },
        door_edge: if id.side == Side::Left {
            Edge::Right
        } else {
            Edge::Left
        },
        offset_m: 0.,
        choice: RoomChoice::default(),
    }
}

// Each preset becomes a normal editable room. Nothing is stored until the
// player applies it. The chosen dimensions, material and opening travel
// with that room, even if later versions change the catalogue.
struct Preset {
    name: &'static str,
    size: [u8; 2],
    spec: RoomSpec,
}

const PRESETS: &[Preset] = {
    use Finish::*;
    use RoomDoor::*;
    use RoomKind::*;
    const fn room(
        name: &'static str,
        size: [u8; 2],
        kind: RoomKind,
        finish: Finish,
        door: RoomDoor,
    ) -> Preset {
        Preset {
            name,
            size,
            spec: RoomSpec { kind, finish, door },
        }
    }
    &[
        room("Theater", [8, 6], Cinema, Walnut, Double),
        room("Aquarium", [8, 6], Aquarium, Limestone, Double),
        room("Library", [6, 5], Library, Walnut, Single),
        room("Dining", [8, 6], Dining, Oak, Double),
        room("Kitchen", [5, 4], Kitchen, Terrazzo, Open),
        room("Living", [7, 6], Living, Oak, Open),
        room("Bedroom", [6, 5], Bedroom, Oak, Single),
        room("Dressing room", [4, 3], Dressing, Walnut, Single),
        room("Bathroom", [4, 3], Bathroom, Limestone, Single),
        room("Study", [5, 4], Study, Oak, Single),
        room("Gym", [7, 5], Gym, Terrazzo, Double),
        room("Bar", [6, 4], Bar, Walnut, Open),
        room("Vault", [5, 4], Vault, Limestone, Single),
    ]
};

pub(in super::super) fn room_label(kind: RoomKind) -> &'static str {
    PRESETS
        .iter()
        .find(|t| t.spec.kind == kind)
        .map_or("Empty", |t| t.name)
}

fn preset(layout: &Layout, at: [f32; 2], index: usize) -> Placement {
    let template = &PRESETS[index];
    let size = template.size.map(f32::from);
    // Keep the anchor fixed while browsing. At an outside edge, slide
    // inward instead of leaving the cursor on an unreachable corner.
    let min = std::array::from_fn(|i| {
        at[i]
            .min(layout.house.max[i] - size[i])
            .max(layout.house.min[i])
    });
    let floor = Rect::between(min, [min[0] + size[0], min[1] + size[1]]);
    let mut p = new_room(layout, floor, template.spec.kind);
    p.room.spec = template.spec;
    let far = if p.door_edge == Edge::Right {
        Edge::Left
    } else {
        Edge::Right
    };
    let mut best = None;
    for side in [p.door_edge, Edge::Rear, Edge::Front, far] {
        let wall = side.wall(floor);
        if wall.at == side.wall(layout.house).at {
            continue;
        }
        if let Some((priority, offset)) = openings(wall, p.room.spec.door, &layout.rooms)
            .into_iter()
            .next()
            && best.is_none_or(|existing| priority < existing)
        {
            best = Some(priority);
            p.door_edge = side;
            p.offset_m = offset;
        }
    }
    p
}

// Keep the original's name, finish and opening. A new identity lets the
// preview draw both rooms, even when the copy is still over its source.
fn copy_room(layout: &Layout, mut p: Placement) -> Placement {
    let source = p.room.floor;
    for (axis, side) in [(0, 1.), (0, -1.), (1, 1.), (1, -1.)] {
        let shift = side * (source.max[axis] - source.min[axis]);
        let mut floor = source;
        floor.min[axis] += shift;
        floor.max[axis] += shift;
        p.room.floor = floor;
        p.room.id = free_room_id(layout, floor);
        let mut candidate = p;
        refit_door(layout, None, &mut candidate);
        if Change::Copy(candidate)
            .checked(layout, Layout::check_geometry)
            .is_ok()
        {
            return candidate;
        }
    }
    // No free neighbour. Start on the original and allow manual placement.
    p.room.floor = source;
    p.room.id = free_room_id(layout, source);
    p
}

// Turn clockwise on the drawing board, anchored at the front left. Only
// slide the footprint if the new far corner would be outside the house.
fn rotate_room(p: &mut Placement, house: Rect) -> bool {
    use Edge::*;
    let mut r = p.room.floor;
    let size = [r.max[1] - r.min[1], r.max[0] - r.min[0]];
    for (axis, length) in size.into_iter().enumerate() {
        if length > house.max[axis] - house.min[axis] {
            return false;
        }
        r.min[axis] = r.min[axis].min(house.max[axis] - length);
        r.max[axis] = r.min[axis] + length;
    }
    p.room.floor = r;
    // Along a horizontal wall positive offsets point right. After a turn
    // that same direction points toward the front (negative Y).
    if matches!(p.door_edge, Front | Rear) && p.offset_m != 0. {
        p.offset_m = -p.offset_m;
    }
    p.door_edge = match p.door_edge {
        Front => Left,
        Left => Rear,
        Rear => Right,
        Right => Front,
    };
    true
}

// Snap offsets to the same half-metre steps as the door tool. Leave at least
// a quarter metre of wall beyond each jamb, including at a T junction.
fn door_offset(wall: Span, door: RoomDoor, low: f32, high: f32, target: f32) -> Option<f32> {
    let mid = (wall.low + wall.high) * 0.5;
    let margin = door.size(wall.high - wall.low).0 * 0.5 + 0.25;
    let first = ((low + margin - mid) * 2.).ceil() * 0.5;
    let last = ((high - margin - mid) * 2.).floor() * 0.5;
    (first <= last).then(|| target.clamp(first, last))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Destination {
    OpenFloor,
    Neighbor,
    AlreadyConnected,
    PastNarrowGap,
}

fn openings(wall: Span, door: RoomDoor, rooms: &[Placement]) -> Vec<(Destination, f32)> {
    use Destination::*;
    let mut neighbors = Vec::new();
    let mut opposite = Vec::new();
    for p in rooms {
        for side in p.room.floor.edges() {
            if side.axis != wall.axis || side.low >= wall.high || side.high <= wall.low {
                continue;
            }
            if side.at == wall.at {
                neighbors.push((side, p));
            } else if (side.at - wall.at).abs() < 2. * WALK_CLEARANCE {
                opposite.push(side);
            }
        }
    }
    neighbors.sort_by(|a, b| a.0.low.total_cmp(&b.0.low));
    opposite.sort_by(|a, b| a.low.total_cmp(&b.low));

    // Prefer the nearest half-metre position between each pair of junctions.
    let mut choices = Vec::new();
    let mut offer = |destination, low, high| {
        let Some(offset) = door_offset(wall, door, low, high, 0.) else {
            return;
        };
        choices.push((destination, offset));
        if destination != OpenFloor || opposite.is_empty() {
            return;
        }
        // The midpoint can face a gap too narrow to walk through. Keep
        // existing door choices first (two opposing openings may align).
        // Try the nearest clear point beyond each obstruction with any
        // remaining access checks, without crossing a T junction.
        let mut from = low;
        let mut try_gap = |a, b| {
            if let Some(other) = door_offset(wall, door, a, b, 0.)
                && other != offset
            {
                choices.push((PastNarrowGap, other));
            }
        };
        for s in &opposite {
            if s.high <= from || s.low >= high {
                continue;
            }
            try_gap(from, s.low);
            from = s.high;
        }
        try_gap(from, high);
    };
    let mut start = wall.low;
    for (side, p) in neighbors {
        let low = side.low.max(start);
        let high = side.high.min(wall.high);
        offer(OpenFloor, start, low);
        start = high;
        if side == p.door_edge.wall(p.room.floor) {
            let center = (side.low + side.high) * 0.5 + p.offset_m;
            let half = p.room.spec.door.size(side.high - side.low).0 * 0.5;
            if center - half < high && center + half > low {
                offer(AlreadyConnected, low, center - half);
                offer(AlreadyConnected, center + half, high);
                continue;
            }
        }
        offer(Neighbor, low, high);
    }
    offer(OpenFloor, start, wall.high);
    choices.sort_by(|(a, x), (b, y)| {
        a.cmp(b)
            .then_with(|| x.abs().total_cmp(&y.abs()))
            .then_with(|| y.total_cmp(x))
    });
    choices
}

// A doorway that fit at the cursor may now straddle a partition, or stand
// too close to one for the walls of the house. Keep
// the chosen wall and offset whenever possible. Only the moving room's
// door may shift, and never while the user is editing the offset itself.
fn refit_door(layout: &Layout, replacing: Option<usize>, p: &mut Placement) {
    let wall = p.door_edge.wall(p.room.floor);
    if wall.at == p.door_edge.wall(layout.house).at || layout.rooms.is_empty() {
        return;
    }
    let mut trial = layout.clone();
    if let Some(i) = replacing {
        trial.rooms.remove(i);
    }
    let i = trial.rooms.len();
    trial.rooms.push(*p);
    let check = rule(layout);
    let found = trial.check_geometry().and_then(|_| check(&trial).map(drop));
    match found {
        Err(LayoutError::DoorSpace(Entrance::Room(id))) if id == p.room.id => {}
        Err(LayoutError::Structure(PlanError::BlockedDoor(Entrance::Room(id))))
            if id == p.room.id => {}
        _ => return,
    }
    // As for freehand rooms, bound the more expensive route checks.
    let previous = p.offset_m;
    for (_, offset) in openings(wall, p.room.spec.door, &trial.rooms[..i])
        .into_iter()
        .filter(|&(_, offset)| offset != previous)
        .take(4)
    {
        trial.rooms[i].offset_m = offset;
        if check(&trial).is_ok() {
            p.offset_m = offset;
            break;
        }
    }
}

fn add_room<T>(
    layout: &mut Layout,
    floor: Rect,
    kind: RoomKind,
    selected: Option<Edge>,
    check: Check<T>,
) -> Result<T, LayoutError> {
    let mut p = new_room(layout, floor, kind);
    if let Some(edge) = selected {
        // Even if there are no viable offsets, the fallback geometry check
        // must test the requested wall. Never silently move a chosen door.
        p.door_edge = edge;
    }
    let i = layout.rooms.len();
    layout.rooms.push(p);
    let far = if p.door_edge == Edge::Right {
        Edge::Left
    } else {
        Edge::Right
    };
    let mut choices = Vec::new();
    let automatic = [p.door_edge, Edge::Rear, Edge::Front, far];
    let edges = if selected.is_some() {
        &automatic[..1]
    } else {
        &automatic[..]
    };
    for &edge in edges {
        let wall = edge.wall(floor);
        if wall.at == edge.wall(layout.house).at {
            continue;
        }
        let options = openings(wall, p.room.spec.door, &layout.rooms[..i]);
        for (rank, (destination, offset)) in options.into_iter().enumerate() {
            choices.push((destination, rank, edge, offset));
        }
    }
    // Try open floor across all walls first. A second door to an already
    // connected room cannot create a missing route to the rest of the house.
    choices.sort_by_key(|&(destination, rank, ..)| (destination, rank));
    choices.dedup_by(|a, b| a.0 == Destination::AlreadyConnected && a.0 == b.0);
    let mut access_error = None;
    // Bound the access flood fills even if a wall borders many rooms.
    for (_, _, edge, offset_m) in choices.into_iter().take(4) {
        layout.rooms[i] = Placement {
            door_edge: edge,
            offset_m,
            ..p
        };
        match check(layout) {
            Err(e @ (LayoutError::NoPath(_) | LayoutError::UnreachableFloor)) => {
                access_error = Some(e)
            }
            // Another place on its walls may leave this door more space.
            Err(e @ LayoutError::DoorSpace(Entrance::Room(id))) if id == p.room.id => {
                access_error = Some(e)
            }
            result => return result,
        }
    }
    // With no candidate let the planner report size, overlap or door errors.
    match access_error {
        Some(e) => Err(e),
        None => check(layout),
    }
}

pub(super) fn adjust(p: &mut Placement, tool: Tool, delta: i32) {
    let bare = !is_furnished(p);
    let size = sides(p);
    let look = &mut p.choice;
    match tool {
        // These three wait until the room has furniture.
        Tool::Style | Tool::Collection | Tool::Feature if bare => return,
        Tool::Style => {
            look.style = cycle(STYLES, look.style, delta);
            return;
        }
        Tool::Collection => {
            let all = picks(p.room.spec.kind, look.furniture, size);
            let now = (look.collection, look.second);
            (look.collection, look.second) = cycle(&all, now, delta);
            return;
        }
        Tool::Finish => {
            look.floor = cycle(GROUNDS, look.floor, delta);
            return;
        }
        Tool::Furniture => {
            look.furniture = cycle(amounts(p.room.spec.kind), look.furniture, delta);
            return;
        }
        Tool::Feature => {
            p.choice.feature = cycle(features(p), p.choice.feature, delta);
            return;
        }
        _ => {}
    }
    let spec = &mut p.room.spec;
    match tool {
        Tool::Type => spec.kind = cycle(KINDS, spec.kind, delta),
        Tool::Wall => {
            use Edge::*;
            p.door_edge = cycle(&[Front, Right, Rear, Left], p.door_edge, delta);
        }
        Tool::Opening => {
            use RoomDoor::*;
            spec.door = cycle(&[Single, Double, Open], spec.door, delta);
        }
        Tool::Offset => p.offset_m += 0.5 * delta as f32,
        _ => return,
    }
    let wall = p.door_edge.wall(p.room.floor);
    p.offset_m = door_offset(wall, spec.door, wall.low, wall.high, p.offset_m).unwrap_or(0.);
}

/// Keep the desk shortcut on the same half-metre grid as the drawing tool.
pub(super) fn adjust_opening(p: &mut Placement, delta: i32) {
    adjust(p, Tool::Opening, delta);
}

fn corner(r: Rect, n: usize) -> [f32; 2] {
    [
        if n == 0 || n == 3 { r.max[0] } else { r.min[0] },
        if n < 2 { r.max[1] } else { r.min[1] },
    ]
}

fn dimensions(r: Rect) -> String {
    format!("{} × {} m", r.max[0] - r.min[0], r.max[1] - r.min[1])
}

impl Drawing {
    pub(super) fn new(layout: &Layout) -> Self {
        // Start off the entry axis, on the same grid as the house corners.
        let h = layout.house;
        Self {
            at: [(h.min[0] + 6.).min(h.max[0]), h.min[1] + 4.],
            mode: Mode::Browse,
            warning: None,
            blocked: None,
            omitted: None,
            committed_fit: Vec::new(),
            advice: None,
            stairs: StairAdvice::default(),
            new_door: None,
            pending: None,
            stick_held: false,
        }
    }

    /// The room whose look is being chosen. It is seen from close by.
    pub(super) fn looked_at(&self) -> Option<usize> {
        use Tool::*;
        match self.mode {
            Mode::Edit(i, _, Style | Collection | Furniture | Feature) => Some(i),
            _ => None,
        }
    }
    /// The room whose set of furniture is being chosen.
    pub(super) fn set_of(&self) -> Option<usize> {
        match self.mode {
            Mode::Edit(i, _, Tool::Collection) => Some(i),
            _ => None,
        }
    }
    /// Put the cursor into the middle of a room.
    #[cfg(test)]
    pub(super) fn look(&mut self, layout: &Layout, room: Rect) {
        self.center(layout.house, room);
    }
    pub(super) fn cursor(&self) -> [f32; 2] {
        match self.mode {
            Mode::Presets(_, p) | Mode::Position(_, p) => p.room.floor.center(),
            _ => self.at,
        }
    }

    fn change(&self) -> Option<Change> {
        match self.mode {
            Mode::Draw(anchor, kind, edge) => {
                Some(Change::Draw(Rect::between(anchor, self.at), kind, edge))
            }
            Mode::Move(i, p) | Mode::Resize(i, p, _) => Some(Change::Place(i, p)),
            Mode::Edit(i, mut p, _) => {
                forget(&mut p);
                Some(Change::Place(i, p))
            }
            Mode::Copy(_, p) | Mode::Presets(_, p) | Mode::Position(_, p) => Some(Change::Copy(p)),
            Mode::Delete(i) => Some(Change::Delete(i)),
            Mode::Browse | Mode::Walls(_) => None,
        }
    }

    fn placement(&self) -> Option<Placement> {
        match self.change()? {
            Change::Place(_, p) | Change::Copy(p) => Some(p),
            Change::Draw(..) | Change::Delete(_) => None,
        }
    }

    pub(super) fn model_edit(&self, layout: &Layout) -> Option<Change> {
        if self.warning.is_some() || self.blocked.is_some() {
            return None;
        }
        match self.change()? {
            edit @ Change::Draw(r, ..) if r.min != r.max => Some(edit),
            edit @ Change::Copy(_) => Some(edit),
            Change::Place(i, p) if layout.rooms.get(i) != Some(&p) => Some(Change::Place(i, p)),
            _ => None,
        }
    }

    // Only changed proposals need a check. Cursor movement in Browse, tool
    // selection and repeated HUD frames all reuse the last result.
    fn update_preview(&mut self, layout: &Layout, before: Option<Change>) {
        let next = self.change();
        if next == before {
            return;
        }
        self.advice = None;
        self.stairs = StairAdvice::default();
        self.new_door = None;
        self.omitted = None;
        self.blocked = match next {
            // The first corner is a pin until the user moves away from it.
            Some(Change::Draw(r, ..)) if r.min == r.max => None,
            Some(Change::Place(i, p)) if layout.rooms.get(i) == Some(&p) => None,
            Some(edit @ (Change::Draw(..) | Change::Place(..) | Change::Copy(_))) => edit
                .checked(layout, Layout::check_geometry)
                .err()
                .map(error),
            Some(Change::Delete(_)) | None => None,
        };
    }

    /// The settled preview checks access and the model budget after the
    /// quick geometry check. Discard its warning on the very next change.
    pub(super) fn block_preview(&mut self, message: &'static str) {
        self.advice = None;
        self.stairs = StairAdvice::default();
        self.new_door = None;
        self.omitted = None;
        self.blocked = Some(message);
    }

    pub(super) fn refresh_fit(&mut self, plan: &Plan) {
        self.advice = None;
        self.stairs = StairAdvice::default();
        self.committed_fit = plan.rooms.iter().map(fit_checker(plan)).collect();
    }

    fn moving(&self) -> Option<Placement> {
        if self.warning.is_some()
            || self
                .blocked
                .is_some_and(|s| s != error(LayoutError::Landing))
        {
            return None;
        }
        match self.mode {
            Mode::Position(_, p) | Mode::Move(_, p) | Mode::Copy(_, p) => Some(p),
            _ => None,
        }
    }

    // One cardinal tap per settled frame. Replay the real move on a copy
    // so the boundary clamp and door refit stay identical to the controls.
    pub(super) fn check_stairs(
        &mut self,
        layout: &Layout,
        now: u64,
        level: usize,
        failure: Option<Blocked>,
        legal: impl FnOnce(&Plan) -> Option<Ends>,
    ) {
        let landing = self.blocked == Some(error(LayoutError::Landing));
        if self.warning.is_some() || (!landing && (self.blocked.is_some() || failure.is_none())) {
            if self.stairs.source.is_some() || self.stairs.browse_idle {
                self.stairs = StairAdvice::default();
            }
            return;
        }
        if let Some((floor, room)) = self.stairs.source
            && (floor != level
                || (!landing && !failure.is_some_and(|f| blocks_room(f, level, room))))
        {
            self.stairs = StairAdvice::default();
        }
        if self.stairs.browse_idle || self.stairs.step.is_some() || now < self.stairs.due {
            return;
        }
        let taps = [
            ("right", 1, 0),
            ("left", -1, 0),
            ("rear", 0, -1),
            ("front", 0, 1),
        ];
        let Some(&(direction, select, department)) = taps.get(self.stairs.next) else {
            return;
        };
        // Browse taps move the cursor and carousel taps change the preset.
        // Validate the next actual positioning mode, without entering it.
        let (mode, p) = match self.mode {
            Mode::Browse if !landing => {
                let Some(i) = self.selected(layout) else {
                    self.stairs.browse_idle = true;
                    return;
                };
                let p = layout.rooms[i];
                (Mode::Move(i, p), p)
            }
            Mode::Presets(i, p) if !landing => (Mode::Position(i, p), p),
            _ => {
                let Some(p) = self.moving() else { return };
                (self.mode, p)
            }
        };
        if self.stairs.source.is_none() {
            if !landing && !failure.is_some_and(|f| blocks_room(f, level, p.room.id)) {
                self.stairs.browse_idle = matches!(self.mode, Mode::Browse);
                return;
            }
            self.stairs.source = Some((level, p.room.id));
            // Browse has no provisional model and therefore no settling timer.
            if matches!(self.mode, Mode::Browse) {
                self.stairs.due = now + 350;
                return;
            }
        }
        self.stairs.next += 1;
        let mut trial = self.clone();
        trial.mode = mode;
        trial.input(
            layout,
            Input {
                select,
                department,
                ..Input::default()
            },
        );
        let Some(moved) = trial.moving() else { return };
        let [x, y] = p.room.floor.min;
        if moved.room.floor.min != [x + select as f32, y - department as f32]
            || moved.offset_m != p.offset_m
        {
            return;
        }
        let Some(change) = trial.change() else { return };
        let index = match change {
            Change::Place(i, _) => i,
            Change::Copy(_) => layout.rooms.len(),
            _ => return,
        };
        let Ok((next, plan)) = change.proposal(layout) else {
            return;
        };
        if next.check_landing().is_ok()
            && keeps_furniture(&plan, index, &self.committed_fit)
            && let Some(ends) = legal(&plan)
        {
            self.stairs.step = Some(direction);
            self.stairs.outline = single(ends);
        }
    }

    pub(super) fn stair_outline(&self, level: usize, view: super::FlightView) -> Option<Rect> {
        let (floor, selected) = self.stairs.source?;
        if floor != level || self.warning.is_some() || self.blocked.is_some() {
            return None;
        }
        let failure = view.err().filter(|f| blocks_room(*f, level, selected))?;
        // A blocked door can be shown even when no single tap fixes it.
        match self.stairs.step {
            Some(_) => self.stairs.outline,
            None => failure.place,
        }
    }

    pub(super) fn stair_hint(&self) -> Option<String> {
        if let Some(step) = self.stairs.step
            && self.warning.is_none()
        {
            return Some(match self.mode {
                Mode::Browse => format!("Edit room  ·  Move 1 m {step} for stairs."),
                Mode::Presets(i, _) => format!(
                    "{}/{} · Position, then move 1 m {step} for stairs.",
                    i + 1,
                    PRESETS.len()
                ),
                _ => format!(
                    "{:?} door  ·  Move 1 m {step} for stairs.",
                    self.moving()?.door_edge
                ),
            });
        }
        // This is the fixed front hall, distinct from any possible
        // route. Never draw a directional stair arrow for an invalid route.
        (self.warning.is_none() && self.blocked == Some(error(LayoutError::Landing))).then(|| {
            let Rect {
                min: [x, y],
                max: [u, v],
            } = LANDING;
            format!("Stair landing  ·  X {x} to {u}, Y {y} to {v} m")
        })
    }

    fn resize_source(&self, layout: &Layout) -> Option<Change> {
        if self.warning.is_some() || self.blocked.is_some() {
            return None;
        }
        match self.mode {
            Mode::Browse => {
                let i = self.selected(layout)?;
                (self.committed_fit.get(i) == Some(&Some(FitIssue::Space))
                    && layout.rooms[i].choice.furniture != Furniture::None)
                    .then(|| Change::Place(i, layout.rooms[i]))
            }
            Mode::Resize(i, p, _) if layout.rooms.get(i) == Some(&p) => (self.committed_fit.get(i)
                == Some(&Some(FitIssue::Space)))
            .then_some(Change::Place(i, p)),
            Mode::Draw(..) | Mode::Resize(..)
                if matches!(self.omitted, Some((_, FitIssue::Space))) =>
            {
                self.change()
            }
            _ => None,
        }
    }

    // Check one outward metre per quiet frame, then cache both success
    // and exhaustion. Never run route checks or build a model in hint().
    pub(super) fn check_resize(
        &mut self,
        layout: &Layout,
        now: u64,
        legal: impl FnOnce(&Layout, &Plan) -> bool,
    ) {
        let Some(source) = self.resize_source(layout) else {
            self.advice = None;
            return;
        };
        let active = match self.mode {
            Mode::Draw(..) => Some(self.at),
            Mode::Resize(_, p, n) => Some(corner(p.room.floor, n)),
            _ => None,
        };
        if !self
            .advice
            .as_ref()
            .is_some_and(|a| a.source == source && a.corner == active)
        {
            self.advice = Some(ResizeAdvice {
                source,
                corner: active,
                // Only edited shapes have already waited for a settled
                // model. Entering Resize on a saved room still needs it.
                due: if self.model_edit(layout).is_none() {
                    now + 350
                } else {
                    now
                },
                next: 0,
                step: None,
            });
            return;
        }
        let probe = self.advice.as_mut().unwrap();
        if now < probe.due || probe.step.is_some() {
            return;
        }
        // Try the two walls on the default resize corner first.
        const STEPS: [(&str, usize, f32); 4] = [
            ("right", 0, 1.),
            ("rear", 1, 1.),
            ("left", 0, -1.),
            ("front", 1, -1.),
        ];
        let Some(&(side, axis, delta)) = STEPS.get(probe.next) else {
            return;
        };
        probe.next += 1;
        let mut edit = source;
        let (index, floor) = match &mut edit {
            Change::Place(i, p) => (*i, &mut p.room.floor),
            Change::Draw(floor, ..) => (layout.rooms.len(), floor),
            Change::Copy(_) | Change::Delete(_) => return,
        };
        let edge = if delta > 0. {
            &mut floor.max[axis]
        } else {
            &mut floor.min[axis]
        };
        if active.is_some_and(|at| at[axis] != *edge) {
            return;
        }
        *edge += delta;
        if let Change::Place(i, ref mut p) = edit {
            // Apply the same offset clamp and partition checks as the
            // controller. Never promise a fix that also moves the door.
            let offset = p.offset_m;
            adjust(p, Tool::Offset, 0);
            refit_door(layout, Some(i), p);
            if p.offset_m != offset {
                return;
            }
        }
        let Ok((next, plan)) = edit.proposal(layout) else {
            return;
        };
        let p = next.rooms[index];
        if let Change::Draw(original, ..) = source {
            // Freehand placement reruns the automatic door search. Do not
            // recommend a step that relies on switching walls or offsets.
            let wall = p.door_edge.wall(original);
            let mut door = wall.center();
            door[if wall.axis == Axis::X { 0 } else { 1 }] += p.offset_m;
            if self.new_door != Some(door) {
                return;
            }
        }
        if !keeps_furniture(&plan, index, &self.committed_fit) {
            return;
        }
        // The fit checker defers a failed panel build to the planner.
        // A larger room must actually be buildable before we recommend it.
        if walls::panels(&plan).is_ok() && legal(&next, &plan) {
            probe.step = Some(side);
        }
    }

    pub(super) fn settle_preview(&mut self, plan: &Plan) {
        self.new_door = None;
        let edited = match self.change() {
            Some(Change::Place(i, _)) => plan.rooms.get(i),
            Some(Change::Draw(..) | Change::Copy(_)) => plan.rooms.last(),
            _ => None,
        };
        self.omitted = edited.and_then(|selected| {
            // Moving a doorway can take the furniture out of a different
            // room. Keep this more specific warning ahead of size advice.
            let check = fit_checker(plan);
            let mut space = None;
            for room in &plan.rooms {
                match check(room) {
                    Some(issue @ FitIssue::Door(door))
                        if room.id == selected.id || door == Entrance::Room(selected.id) =>
                    {
                        return Some((room.spec.kind, issue));
                    }
                    Some(FitIssue::Space) if room.id == selected.id => {
                        space = Some((room.spec.kind, FitIssue::Space));
                    }
                    _ => {}
                }
            }
            space
        });
        if let Mode::Draw(anchor, kind, selected) = self.mode
            && let Some(room) = plan.rooms.last()
            && room.floor == Rect::between(anchor, self.at)
            && room.spec.kind == kind
        {
            self.new_door = plan
                .doors
                .iter()
                .find(|d| {
                    d.entrance == Entrance::Room(room.id)
                        && selected.is_none_or(|edge| edge.wall(room.floor).collinear(d.span))
                })
                .map(|d| d.span.center());
        }
    }

    pub(super) fn proposed_door(&self) -> Option<[f32; 2]> {
        if matches!(self.mode, Mode::Draw(..)) && self.warning.is_none() && self.blocked.is_none() {
            self.new_door
        } else {
            None
        }
    }

    pub(super) fn preview(&self) -> Option<Rect> {
        match self.mode {
            Mode::Draw(anchor, ..) => Some(Rect::between(anchor, self.at)),
            Mode::Presets(_, p)
            | Mode::Position(_, p)
            | Mode::Move(_, p)
            | Mode::Copy(_, p)
            | Mode::Resize(_, p, _) => Some(p.room.floor),
            _ => None,
        }
    }

    /// Only the overlay sees the in-progress room and its doorway marker.
    pub(super) fn provisional(&self) -> Option<(Room, [f32; 2])> {
        let p = self.placed()?;
        // The tool already adjusts the offset for the opening style. Its
        // centre doesn't need a valid width or a fresh access check.
        let wall = p.door_edge.wall(p.room.floor);
        let mut center = wall.center();
        center[usize::from(wall.axis == Axis::Y)] += p.offset_m;
        Some((p.room, center))
    }

    fn placed(&self) -> Option<Placement> {
        match self.mode {
            Mode::Presets(_, p)
            | Mode::Position(_, p)
            | Mode::Edit(_, p, _)
            | Mode::Move(_, p)
            | Mode::Copy(_, p)
            | Mode::Resize(_, p, _) => Some(p),
            _ => None,
        }
    }

    /// The word for the floor of a room on the board, before the builder has
    /// been over the drawing.
    pub(super) fn floor_word(&self, layout: &Layout, room: Room) -> &'static str {
        let mut p = new_room(layout, room.floor, room.spec.kind);
        let mut all = self
            .placed()
            .into_iter()
            .chain(layout.rooms.iter().copied());
        if let Some(found) = all.find(|p| p.room.id == room.id) {
            p = found;
        }
        p.room = room;
        floor_label(Some(floor_of(&layout.choice, &p)))
    }

    pub(super) fn selected(&self, layout: &Layout) -> Option<usize> {
        match self.mode {
            // A point exactly on an edge can start an adjoining room.
            Mode::Browse => layout.rooms.iter().position(|p| {
                let r = p.room.floor;
                (0..2).all(|i| r.min[i] < self.at[i] && self.at[i] < r.max[i])
            }),
            Mode::Draw(..) | Mode::Presets(..) | Mode::Position(..) | Mode::Walls(_) => None,
            Mode::Move(i, _)
            | Mode::Copy(i, _)
            | Mode::Resize(i, _, _)
            | Mode::Edit(i, _, _)
            | Mode::Delete(i) => (i < layout.rooms.len()).then_some(i),
        }
    }

    /// The outside wall whose windows are being chosen.
    pub(super) fn wall(&self) -> Option<usize> {
        match self.mode {
            Mode::Walls(i) => Some(i),
            _ => None,
        }
    }

    fn nearest_wall(&self, house: Rect) -> usize {
        let [x, y] = self.at;
        let gaps = [
            y - house.min[1],
            house.max[1] - y,
            x - house.min[0],
            house.max[0] - x,
        ];
        (0..4)
            .min_by(|&a, &b| gaps[a].total_cmp(&gaps[b]))
            .unwrap_or(0)
    }

    pub(super) fn rejected(&mut self, message: &'static str) {
        self.stairs = StairAdvice::default();
        if let Some((mode, at)) = self.pending.take() {
            self.mode = mode;
            self.at = at;
        }
        self.warning = Some(message);
    }

    fn center(&mut self, house: Rect, floor: Rect) {
        let mid = floor.center();
        self.at = std::array::from_fn(|i| house.min[i] + (mid[i] - house.min[i]).round());
    }

    // Recheck walking access even if A was pressed before the preview settled.
    fn confirm(&mut self, layout: &Layout) -> Action {
        let Some(change) = self.change() else {
            return Action::Stay;
        };
        let next = match change.proposal(layout) {
            Ok((next, _)) => next,
            Err(e) => {
                self.blocked = Some(error(e));
                return Action::Stay;
            }
        };
        self.blocked = None;
        self.omitted = None;
        self.pending = Some((self.mode, self.at));
        self.stairs = StairAdvice::default();
        self.mode = Mode::Browse;
        match change {
            Change::Draw(floor, ..) => self.center(layout.house, floor),
            Change::Place(_, p) | Change::Copy(p) => self.center(layout.house, p.room.floor),
            Change::Delete(_) => {}
        }
        if &next == layout {
            Action::Stay
        } else {
            Action::Apply(next)
        }
    }

    fn step(&mut self, key: Input) -> [f32; 2] {
        // A held stick sends the same axes every frame. Rearm only at neutral
        // so a single flick always travels four metres, regardless of FPS.
        let [x, y] = key.movement;
        let peak = x.abs().max(y.abs());
        let flick = !self.stick_held && peak >= 0.6;
        self.stick_held = flick || (self.stick_held && peak > 0.25);
        if key.select != 0 || key.department != 0 {
            let step = if key.turn > 0.5 { 4. } else { 1. };
            [key.select as f32 * step, -(key.department as f32) * step]
        } else if flick {
            if x.abs() > y.abs() {
                [4. * x.signum(), 0.]
            } else {
                [0., 4. * y.signum()]
            }
        } else {
            [0.; 2]
        }
    }

    pub(super) fn input(&mut self, layout: &Layout, key: Input) -> Action {
        self.pending = None;
        let delta = self.step(key);
        let house = layout.house;
        if key.back {
            self.advice = None;
            self.stairs = StairAdvice::default();
            self.warning = None;
            self.blocked = None;
            self.omitted = None;
            self.new_door = None;
            match self.mode {
                Mode::Browse => return Action::Exit,
                Mode::Draw(anchor, ..) => self.at = anchor,
                Mode::Position(index, p) => {
                    self.mode = Mode::Presets(index, p);
                    self.update_preview(layout, None);
                    return Action::Stay;
                }
                _ => {
                    if let Some(i) = self.selected(layout) {
                        self.center(house, layout.rooms[i].room.floor);
                    }
                }
            }
            self.mode = Mode::Browse;
            return Action::Stay;
        }
        if matches!(self.mode, Mode::Browse | Mode::Walls(_)) && (key.store || key.reset) {
            self.stairs = StairAdvice::default();
            self.warning = None;
            return if key.store {
                Action::Undo
            } else {
                Action::Redo
            };
        }
        let pick_wall = key.reset
            && matches!(
                self.mode,
                Mode::Position(..) | Mode::Draw(..) | Mode::Move(..) | Mode::Copy(..)
            );
        if let Mode::Walls(i) = self.mode {
            if key.select == 0 && key.department == 0 {
                return Action::Stay;
            }
            self.warning = None;
            let i = cycle(ROUND, i, key.department);
            self.mode = Mode::Walls(i);
            if key.select == 0 {
                return Action::Stay;
            }
            let mut next = layout.clone();
            next.windows[i] = other_windows(next.windows[i], key.select);
            return Action::Apply(next);
        }
        if matches!(self.mode, Mode::Browse) && key.grid && !key.accept && !key.catalog {
            self.warning = None;
            self.stairs = StairAdvice::default();
            self.mode = Mode::Walls(self.nearest_wall(house));
            return Action::Stay;
        }
        if !key.accept && !key.store && !key.catalog && !pick_wall && delta == [0.; 2] {
            return Action::Stay;
        }
        let before = self.change();
        self.warning = None;
        let nudge = |i: usize, value: f32| (value + delta[i]).clamp(house.min[i], house.max[i]);
        match self.mode {
            Mode::Browse => {
                self.at = std::array::from_fn(|i| nudge(i, self.at[i]));
                self.stairs.browse_idle = false;
                // Browse has no Change, even when crossing a wall. Invalidate
                // immediately on leaving this room, keep the proof inside it.
                if let Some((_, room)) = self.stairs.source
                    && self
                        .selected(layout)
                        .is_none_or(|i| layout.rooms[i].room.id != room)
                {
                    self.stairs = StairAdvice::default();
                }
                if key.catalog {
                    if layout.rooms.len() >= MAX_ROOMS {
                        self.warning = Some(error(LayoutError::RoomLimit));
                        return Action::Stay;
                    }
                    self.mode = Mode::Presets(0, preset(layout, self.at, 0));
                } else if key.accept {
                    if let Some(i) = self.selected(layout) {
                        self.mode = Mode::Edit(i, layout.rooms[i], Tool::Move);
                    } else {
                        self.mode = Mode::Draw(self.at, RoomKind::Living, None);
                    }
                }
            }
            Mode::Presets(index, p) => {
                if key.accept {
                    self.mode = Mode::Position(index, p);
                } else if delta != [0.; 2] {
                    let step = if delta[0] != 0. { delta[0] } else { -delta[1] };
                    let n = (index as i32 + step.signum() as i32).rem_euclid(PRESETS.len() as i32)
                        as usize;
                    self.mode = Mode::Presets(n, preset(layout, self.at, n));
                }
            }
            Mode::Draw(anchor, kind, edge) => {
                self.at = std::array::from_fn(|i| nudge(i, self.at[i]));
                let step = i32::from(key.catalog) - i32::from(key.store);
                use Edge::*;
                let wall = cycle(
                    &[None, Some(Front), Some(Right), Some(Rear), Some(Left)],
                    edge,
                    i32::from(pick_wall),
                );
                self.mode = Mode::Draw(anchor, cycle(KINDS, kind, step), wall);
                if key.accept {
                    return self.confirm(layout);
                }
            }
            Mode::Edit(i, mut p, tool) => {
                let tool = cycle(&tools(p.room.spec.kind), tool, key.department);
                if key.select != 0 {
                    adjust(&mut p, tool, key.select);
                    // The set of its own style is the one it has already.
                    let own = Collection(style_of(&layout.choice, &p));
                    let now = (p.choice.collection, p.choice.second);
                    if tool == Tool::Collection && now == (Some(own), false) {
                        adjust(&mut p, tool, key.select);
                    }
                    if matches!(tool, Tool::Wall | Tool::Opening) {
                        refit_door(layout, Some(i), &mut p);
                    }
                }
                self.mode = Mode::Edit(i, p, tool);
                if key.catalog && tool == Tool::Move {
                    if layout.rooms.len() >= MAX_ROOMS {
                        self.warning = Some(error(LayoutError::RoomLimit));
                        return Action::Stay;
                    }
                    let copy = copy_room(layout, p);
                    self.center(house, copy.room.floor);
                    self.mode = Mode::Copy(i, copy);
                } else if key.accept {
                    self.mode = match tool {
                        Tool::Move => Mode::Move(i, p),
                        Tool::Resize => {
                            self.at = p.room.floor.max;
                            Mode::Resize(i, p, 0)
                        }
                        Tool::Delete => Mode::Delete(i),
                        _ => return self.confirm(layout),
                    };
                }
            }
            Mode::Move(i, mut p) | Mode::Copy(i, mut p) | Mode::Position(i, mut p) => {
                if key.store && !rotate_room(&mut p, house) {
                    self.warning = Some("Too long to turn. Resize the room first.");
                    return Action::Stay;
                }
                if pick_wall {
                    adjust(&mut p, Tool::Wall, 1);
                }
                let r = &mut p.room.floor;
                for (axis, d) in delta.into_iter().enumerate() {
                    let low = house.min[axis] - r.min[axis];
                    let high = house.max[axis] - r.max[axis];
                    // A preset may be wider than a small lot before rotation.
                    if low > high {
                        continue;
                    }
                    let shift = d.clamp(low, high);
                    r.min[axis] += shift;
                    r.max[axis] += shift;
                }
                if key.store || pick_wall || delta != [0.; 2] {
                    let replacing = matches!(self.mode, Mode::Move(..)).then_some(i);
                    refit_door(layout, replacing, &mut p);
                }
                self.mode = match self.mode {
                    Mode::Position(..) => Mode::Position(i, p),
                    mode => {
                        self.center(house, p.room.floor);
                        if matches!(mode, Mode::Copy(..)) {
                            Mode::Copy(i, p)
                        } else {
                            Mode::Move(i, p)
                        }
                    }
                };
                if key.accept {
                    return self.confirm(layout);
                }
            }
            Mode::Resize(i, mut p, mut n) => {
                if key.store {
                    // Same rectangle, different movable edges. Invalidate before hint().
                    self.advice = None;
                    n = (n + 1) % 4;
                }
                let r = &mut p.room.floor;
                let at = corner(*r, n);
                let fixed = corner(*r, (n + 2) % 4);
                self.at = std::array::from_fn(|axis| {
                    let target = nudge(axis, at[axis]);
                    if at[axis] > fixed[axis] {
                        target.max(fixed[axis] + 3.)
                    } else {
                        target.min(fixed[axis] - 3.)
                    }
                });
                *r = Rect::between(fixed, self.at);
                adjust(&mut p, Tool::Offset, 0);
                if delta != [0.; 2] {
                    refit_door(layout, Some(i), &mut p);
                }
                self.mode = Mode::Resize(i, p, n);
                if key.accept {
                    return self.confirm(layout);
                }
            }
            Mode::Delete(_) => {
                if key.accept {
                    return self.confirm(layout);
                }
            }
            Mode::Walls(_) => {}
        }
        self.update_preview(layout, before);
        Action::Stay
    }

    pub(super) fn hint(
        &self,
        layout: &Layout,
        can_redo: bool,
    ) -> (String, String, &'static [Prompt], bool) {
        const PAD: Prompt = ("D-Pad", "Arrows", "1 m");
        const JUMP: Prompt = ("L Stick", "WASD", "4 m");
        const CANCEL: Prompt = ("B", "Backspace", "Cancel");
        const APPLY: Prompt = ("A", "Enter", "Apply");
        const UNDO: Prompt = ("X", "X", "Undo");
        const REDO: Prompt = ("RS Click", "C", "Redo");
        const DESK: Prompt = ("B", "Backspace", "Desk");
        const MARK: Prompt = ("A", "Enter", "Mark corner");
        const EDIT: Prompt = ("A", "Enter", "Edit room");
        const PRESET: Prompt = ("Y", "F", "Preset rooms");
        const GLASS: Prompt = ("LS Click", "Ctrl", "Windows");
        const MARK_CONTROLS: &[Prompt] = &[PAD, JUMP, PRESET, GLASS, MARK, UNDO, DESK];
        const EDIT_CONTROLS: &[Prompt] = &[PAD, JUMP, PRESET, GLASS, EDIT, UNDO, DESK];
        const MARK_REDO: &[Prompt] = &[PAD, JUMP, PRESET, GLASS, MARK, UNDO, REDO, DESK];
        const EDIT_REDO: &[Prompt] = &[PAD, JUMP, PRESET, GLASS, EDIT, UNDO, REDO, DESK];
        const WALL: Prompt = ("D-Pad U/D", "↑ ↓", "Wall");
        const AMOUNT: Prompt = ("D-Pad L/R", "← →", "Change");
        const DONE: Prompt = ("B", "Backspace", "Done");
        const WALLS: &[Prompt] = &[WALL, AMOUNT, UNDO, DONE];
        const WALLS_REDO: &[Prompt] = &[WALL, AMOUNT, UNDO, REDO, DONE];
        const CHOOSE: &[Prompt] = &[
            ("D-Pad L/R", "← →", "Browse rooms"),
            ("A", "Enter", "Position"),
            CANCEL,
        ];
        const DRAW: &[Prompt] = &[
            PAD,
            JUMP,
            ("X / Y", "X / F", "Room type"),
            ("RS Click", "C", "Door wall"),
            ("A", "Enter", "Build room"),
            CANCEL,
        ];
        const MOVE: &[Prompt] = &[
            PAD,
            JUMP,
            ("X", "X", "Rotate"),
            ("RS Click", "C", "Door wall"),
            APPLY,
            CANCEL,
        ];
        const RESIZE: &[Prompt] = &[PAD, JUMP, ("X", "X", "Next corner"), APPLY, CANCEL];
        const TOOL: Prompt = ("D-Pad U/D", "↑ ↓", "Tool");
        const PICK: &[Prompt] = &[TOOL, ("A", "Enter", "Select"), CANCEL];
        const MOVE_PICK: &[Prompt] = &[
            TOOL,
            ("A", "Enter", "Move"),
            ("Y", "F", "Copy room"),
            CANCEL,
        ];
        const CHANGE: &[Prompt] = &[TOOL, ("D-Pad L/R", "← →", "Change"), APPLY, CANCEL];
        const DELETE: &[Prompt] = &[("A", "Enter", "Remove room"), CANCEL];

        let [x, y] = self.at;
        let (title, detail, controls) = match self.mode {
            Mode::Browse => {
                if let Some(i) = self.selected(layout) {
                    let room = layout.rooms[i].room;
                    (
                        format!(
                            "{}  ·  {}",
                            room_label(room.spec.kind),
                            dimensions(room.floor)
                        ),
                        "Move onto a wall to start an adjoining room.".into(),
                        if can_redo { EDIT_REDO } else { EDIT_CONTROLS },
                    )
                } else {
                    // The sheet is cropped to the house. Identify the off-sheet
                    // garage from the street on clear ground-floor space only.
                    // The Mark corner binding remains available below the plan.
                    let detail = if layout.upstairs || layout.garage.bays == 0 {
                        format!("X {x}  Y {y} m  ·  Mark the first corner.")
                    } else {
                        let garage = layout.garage;
                        let side = match garage.side {
                            Side::Left => "left",
                            Side::Right => "right",
                        };
                        format!(
                            "X {x}  Y {y} m · {:?} {}-car garage, {side}",
                            garage.attachment, garage.bays
                        )
                    };
                    (
                        format!("Floor plan  ·  {} / 16 rooms", layout.rooms.len()),
                        detail,
                        if can_redo { MARK_REDO } else { MARK_CONTROLS },
                    )
                }
            }
            Mode::Presets(i, p) => (
                format!("{}  ·  {}", PRESETS[i].name, dimensions(p.room.floor)),
                format!(
                    "Preset {} of {}  ·  {} floor  ·  {:?} door",
                    i + 1,
                    PRESETS.len(),
                    floor_label(Some(floor_of(&layout.choice, &p))),
                    p.room.spec.door
                ),
                CHOOSE,
            ),
            Mode::Position(i, p) => (
                format!("Place {}  ·  {}", PRESETS[i].name, dimensions(p.room.floor)),
                format!("{:?} door  ·  Resize after placing", p.door_edge),
                MOVE,
            ),
            Mode::Draw(anchor, kind, edge) => (
                format!(
                    "New room  ·  {}",
                    dimensions(Rect::between(anchor, self.at))
                ),
                format!(
                    "X {x}  Y {y} m  ·  {}  ·  Door {}",
                    room_label(kind),
                    edge.map_or_else(|| "Auto".into(), |wall| format!("{wall:?}"))
                ),
                DRAW,
            ),
            Mode::Move(_, p) | Mode::Copy(_, p) => (
                format!(
                    "{} {}  ·  {}",
                    if matches!(self.mode, Mode::Copy(..)) {
                        "Copy"
                    } else {
                        "Move"
                    },
                    room_label(p.room.spec.kind),
                    dimensions(p.room.floor)
                ),
                format!("{:?} door  ·  X {x}  Y {y} m", p.door_edge),
                MOVE,
            ),
            Mode::Resize(_, p, n) => {
                let r = p.room.floor;
                let [x, y] = corner(r, n);
                let end = if y == r.max[1] { "Rear" } else { "Front" };
                let side = if x == r.max[0] { "right" } else { "left" };
                let tip = if (0..2).any(|i| r.max[i] - r.min[i] <= 3.) {
                    "3 m minimum"
                } else {
                    "Move either wall"
                };
                (
                    format!(
                        "Resize {}  ·  {}",
                        room_label(p.room.spec.kind),
                        dimensions(p.room.floor)
                    ),
                    format!("{end} {side} corner  ·  {tip}"),
                    RESIZE,
                )
            }
            Mode::Delete(i) => (
                format!("Remove {}?", room_label(layout.rooms[i].room.spec.kind)),
                "The room will become open floor.".into(),
                DELETE,
            ),
            Mode::Walls(i) => {
                let amount = layout.windows[i];
                (
                    format!("{} wall  ·  Windows: {}", FACES[i], windows_label(amount)),
                    taken_note(layout, i).unwrap_or_else(|| windows_note(amount).into()),
                    if can_redo { WALLS_REDO } else { WALLS },
                )
            }
            Mode::Edit(i, p, tool) => {
                let spec = p.room.spec;
                let kind = room_label(spec.kind);
                let look = p.choice;
                let house = layout.choice.style;
                let (label, controls) = match tool {
                    Tool::Move => ("Move room".into(), MOVE_PICK),
                    Tool::Resize => ("Resize room".into(), PICK),
                    Tool::Type => (format!("Room type  ·  {kind}"), CHANGE),
                    Tool::Finish => (
                        format!("Floor  ·  {}", floor_words(&layout.choice, &p).0),
                        CHANGE,
                    ),
                    Tool::Wall => (format!("Door wall  ·  {:?}", p.door_edge), CHANGE),
                    Tool::Opening => (format!("Door style  ·  {:?}", spec.door), CHANGE),
                    Tool::Offset => (format!("Door offset  ·  {:+} m", p.offset_m), CHANGE),
                    Tool::Style => (format!("Style  ·  {}", style_label(look.style)), CHANGE),
                    Tool::Collection => (set_title(collection_words(&layout.choice, &p).0), CHANGE),
                    Tool::Furniture => (
                        format!("Furniture  ·  {}", furniture_label(in_force(&p).0)),
                        CHANGE,
                    ),
                    Tool::Feature => (
                        format!("Feature wall  ·  {}", feature_label(in_force(&p).1)),
                        CHANGE,
                    ),
                    Tool::Delete => ("Remove room…".into(), PICK),
                };
                let detail = match tool {
                    Tool::Offset => {
                        let direction = match p.door_edge {
                            Edge::Left | Edge::Right => "rear",
                            _ => "right",
                        };
                        format!("{:?} wall  ·  + moves toward the {direction}.", p.door_edge)
                    }
                    Tool::Finish => floor_words(&layout.choice, &p).1,
                    Tool::Style | Tool::Collection if !is_furnished(&p) => {
                        "This room has no furniture to style.".into()
                    }
                    Tool::Collection => collection_words(&layout.choice, &p).1,
                    Tool::Style => match look.style {
                        Some(style) => style_note(style, look.floor),
                        None => format!("Same as the house: {}.", house_label(house)),
                    },
                    Tool::Furniture => furniture_note(in_force(&p).0, spec.kind).into(),
                    Tool::Feature => match chosen_wall(layout.house, &p) {
                        Some(w) if layout.windows[w] == Windows::Most => GLASS_FIRST.into(),
                        _ => feature_note(&p).into(),
                    },
                    _ => {
                        let all = tools(spec.kind);
                        let n = all.iter().position(|&t| t == tool).unwrap_or(0) + 1;
                        let (size, of) = (dimensions(p.room.floor), all.len());
                        let room = i + 1;
                        format!("Room {room}  ·  {kind}  ·  {size}  ·  Tool {n} / {of}")
                    }
                };
                (label, detail, controls)
            }
        };
        let issue = self.warning.or(self.blocked);
        let omitted = match self.mode {
            Mode::Browse => self.selected(layout).and_then(|i| {
                let reason = self.committed_fit.get(i).copied().flatten()?;
                Some((layout.rooms[i].room.spec.kind, reason))
            }),
            Mode::Resize(i, p, _) if layout.rooms.get(i) == Some(&p) => self
                .committed_fit
                .get(i)
                .copied()
                .flatten()
                .map(|issue| (p.room.spec.kind, issue)),
            Mode::Delete(_) | Mode::Presets(..) | Mode::Walls(_) => None,
            _ => self.omitted,
        };
        let wanted = match self.mode {
            Mode::Browse => self
                .selected(layout)
                .is_none_or(|i| layout.rooms[i].choice.furniture != Furniture::None),
            _ => self
                .placement()
                .is_none_or(|p| p.choice.furniture != Furniture::None),
        };
        let detail = match omitted.filter(|_| wanted) {
            Some((kind, FitIssue::Door(_))) => {
                format!(
                    "{} empty  ·  Move the door to fit furniture.",
                    room_label(kind)
                )
            }
            Some((kind, FitIssue::Space)) => {
                let label = room_label(kind);
                let step = self
                    .advice
                    .as_ref()
                    .filter(|a| self.resize_source(layout) == Some(a.source))
                    .and_then(|a| a.step);
                match step {
                    Some(side) => format!("{label} empty  ·  Extend {side} wall 1 m."),
                    None => format!("{label} empty  ·  Enlarge the room for furniture."),
                }
            }
            None => detail,
        };
        // A warning replaces the detail line. Keep the selected side visible
        // while the player tries another wall or moves the second corner.
        let title = match (issue, self.mode) {
            (Some(_), Mode::Draw(anchor, _, Some(side))) => {
                let floor = Rect::between(anchor, self.at);
                format!("{side:?} door  ·  {}", dimensions(floor))
            }
            _ => title,
        };
        (
            title,
            issue.map_or(detail, String::from),
            controls,
            issue.is_none(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> (Drawing, Layout) {
        let layout = Layout::blank(28, 18, Design::default().garage);
        (Drawing::new(&layout), layout)
    }

    // These are the original room sizes in saved drawings. Pin the
    // doors too, so the old access and resize cases stay reproducible.
    fn compact(layout: &Layout, [x, y]: [f32; 2], kind: RoomKind) -> Placement {
        let (depth, finish, door) = match kind {
            RoomKind::Aquarium => (4., Finish::Limestone, RoomDoor::Single),
            RoomKind::Dining => (5., Finish::Oak, RoomDoor::Double),
            _ => unreachable!(),
        };
        let mut p = new_room(layout, Rect::between([x, y], [x + 6., y + depth]), kind);
        p.room.spec = RoomSpec { kind, finish, door };
        p
    }

    fn pad(right: i32, down: i32) -> Input {
        Input {
            select: right,
            department: down,
            ..Input::default()
        }
    }

    fn a() -> Input {
        Input {
            accept: true,
            ..Input::default()
        }
    }
    fn b() -> Input {
        Input {
            back: true,
            ..Input::default()
        }
    }
    fn x() -> Input {
        Input {
            store: true,
            ..Input::default()
        }
    }

    fn apply(draw: &mut Drawing, layout: &mut Layout) {
        let Action::Apply(next) = draw.input(layout, a()) else {
            panic!("Expected a valid change. {:?}", draw.hint(layout, false));
        };
        assert!(next.plan().is_ok());
        *layout = next;
    }

    fn first_room(draw: &mut Drawing, layout: &mut Layout) {
        assert_eq!(draw.input(layout, a()), Action::Stay);
        for key in [pad(1, 0), pad(0, -1)] {
            draw.input(layout, Input { turn: 1., ..key });
        }
        assert!(layout.rooms.is_empty());
        assert_eq!(draw.preview(), Some(Rect::between([-8., 4.], [-4., 8.])));
        apply(draw, layout);
        assert_eq!(draw.selected(layout), Some(0));
    }

    #[test]
    fn off_sheet_garage_follows_the_ground_plan_without_changing_the_controls() {
        let (draw, mut layout) = setup();
        let original = draw.hint(&layout, false);
        assert_eq!(original.1, "X -8  Y 4 m · Attached 3-car garage, right");
        assert!(original.2.contains(&("A", "Enter", "Mark corner")));
        layout.garage.side = Side::Left;
        layout.garage.attachment = Attachment::Detached;
        layout.garage.drive = Drive::OuterSide;
        for bays in GARAGE_BAYS {
            layout.garage.bays = bays;
            let (title, detail, controls, ok) = draw.hint(&layout, false);
            assert!(ok);
            assert_eq!(
                detail,
                format!("X -8  Y 4 m · Detached {bays}-car garage, left")
            );
            assert_eq!(title, original.0);
            assert_eq!(controls, original.2);
        }
        layout.upstairs = true;
        let (_, detail, controls, _) = draw.hint(&layout, true);
        assert_eq!(detail, "X -8  Y 4 m  ·  Mark the first corner.");
        assert!(controls.contains(&("RS Click", "C", "Redo")));
    }

    #[test]
    fn off_sheet_garage_yields_to_stair_warnings_and_selected_rooms() {
        let (mut draw, mut layout) = setup();
        draw.blocked = Some(error(LayoutError::Landing));
        let (_, detail, _, ok) = draw.hint(&layout, false);
        assert!(!ok);
        assert_eq!(detail, error(LayoutError::Landing));
        assert!(draw.stair_hint().unwrap().starts_with("Stair landing"));
        draw.blocked = None;
        first_room(&mut draw, &mut layout);
        let (_, detail, controls, _) = draw.hint(&layout, false);
        assert_eq!(detail, "Move onto a wall to start an adjoining room.");
        assert!(controls.contains(&("A", "Enter", "Edit room")));
    }

    #[test]
    fn resizing_names_the_movable_corner_and_only_marks_the_limit_when_reached() {
        let (mut d, mut layout) = setup();
        first_room(&mut d, &mut layout);
        d.mode = Mode::Resize(0, layout.rooms[0], 0);
        for name in ["Rear right", "Rear left", "Front left", "Front right"] {
            assert_eq!(
                d.hint(&layout, false).1,
                format!("{name} corner  ·  Move either wall")
            );
            d.input(&layout, x());
        }
        d.input(&layout, pad(-1, 0));
        assert_eq!(
            d.hint(&layout, false).1,
            "Rear right corner  ·  3 m minimum"
        );
        d.input(&layout, pad(1, 0));
        assert_eq!(
            d.hint(&layout, false).1,
            "Rear right corner  ·  Move either wall"
        );
    }

    #[test]
    fn all_presets_preview_before_placement_and_become_ordinary_editable_rooms() {
        for &kind in KINDS {
            assert_eq!(
                PRESETS.iter().filter(|t| t.spec.kind == kind).count(),
                usize::from(kind != RoomKind::Empty)
            );
        }
        let catalog = Input {
            catalog: true,
            ..Input::default()
        };
        for upstairs in [false, true] {
            for (n, template) in PRESETS.iter().enumerate() {
                let (mut d, mut l) = setup();
                l.upstairs = upstairs;
                assert_eq!(d.input(&l, catalog), Action::Stay);
                for _ in 0..n {
                    assert_eq!(d.input(&l, pad(1, 0)), Action::Stay);
                }
                let (room, _) = d.provisional().unwrap();
                assert_eq!(room.spec, template.spec);
                assert_eq!(room.floor.min, [-8., 4.]);
                assert_eq!(
                    room.floor.max,
                    [
                        -8. + f32::from(template.size[0]),
                        4. + f32::from(template.size[1])
                    ]
                );
                let plan = d.model_edit(&l).unwrap().plan(&l).unwrap();
                assert_eq!(plan.rooms[0], room);
                assert_eq!(d.input(&l, a()), Action::Stay);
                assert!(l.rooms.is_empty());
                apply(&mut d, &mut l);
                assert_eq!(l.rooms[0].room, room);
                assert_eq!(d.selected(&l), Some(0));
                d.input(&l, a());
                assert!(matches!(d.mode, Mode::Edit(0, _, Tool::Move)));
            }
        }
    }

    #[test]
    fn rear_corner_presets_follow_the_controller_and_reopen_on_the_same_floor() {
        use super::super::{Draft, Flights, Site, model, save};

        let mut draft = Draft::default();
        draft.add_floor().unwrap();
        let mut d = Drawing::new(&draft.current);
        let flick = |d: &mut Drawing, l: &Layout, movement| {
            let press = Input {
                movement,
                ..Input::default()
            };
            for key in [press, press, Input::default()] {
                assert_eq!(d.input(l, key), Action::Stay);
            }
        };
        assert_eq!(d.cursor(), [-8., 4.]);
        for movement in [[-1., 0.], [-1., 0.], [0., 1.], [0., 1.]] {
            flick(&mut d, &draft.current, movement);
        }
        for (index, kind, finish, edge, x) in [
            (1, RoomKind::Aquarium, Finish::Limestone, Edge::Right, -10.),
            (3, RoomKind::Dining, Finish::Oak, Edge::Left, 10.),
        ] {
            if index == 3 {
                for _ in 0..4 {
                    flick(&mut d, &draft.current, [1., 0.]);
                }
                // Selecting the room near the rear wall pulls it 3 m
                // toward the front, keeping all four corners on the lot.
                assert_eq!(d.cursor(), [6., 15.]);
            } else {
                assert_eq!(d.cursor(), [-14., 12.]);
            }
            let l = &mut draft.current;
            d.input(
                l,
                Input {
                    catalog: true,
                    ..Input::default()
                },
            );
            for _ in 0..index {
                d.input(l, pad(1, 0));
            }
            let (room, door) = d.provisional().unwrap();
            assert_eq!(
                room.spec,
                RoomSpec {
                    kind,
                    finish,
                    door: RoomDoor::Double
                }
            );
            assert_eq!(room.floor, Rect::between([x - 4., 12.], [x + 4., 18.]));
            assert_eq!(door, [x.signum() * 6., 15.]);
            let preview = d.model_edit(l).unwrap().plan(l).unwrap();
            assert_eq!(fit_checker(&preview)(&room), None);
            assert_eq!(d.input(l, a()), Action::Stay);
            assert_eq!(d.provisional(), Some((room, door)));
            apply(&mut d, l);
            assert_eq!(l.plan().unwrap(), preview);
            let p = l.rooms.last().unwrap();
            assert_eq!((p.door_edge, p.offset_m), (edge, 0.));
            assert_eq!(d.cursor(), [x, 15.]);
            let flights = Flights::prepare(&draft, &preview, None).unwrap();
            let down = flights.view(1).unwrap().down.unwrap();
            assert!(down.center()[0] > 0.);
            assert!(model::fits(&preview));
        }
        for _ in 0..2 {
            flick(&mut d, &draft.current, [-1., 0.]);
        }
        assert_eq!(d.cursor(), [2., 15.]);
        assert_eq!(d.selected(&draft.current), None);
        assert_eq!(d.input(&draft.current, b()), Action::Exit);
        let lines = save::lines(&draft);
        assert!(lines[2].ends_with("room left 0 rear -14 12 -6 18 aquarium limestone double right 0 room right 0 rear 6 12 14 18 dining oak double left 0"));
        let reopened = save::read(&lines).unwrap();
        assert_eq!(reopened, draft);
        assert!(reopened.layouts().next().unwrap().rooms.is_empty());
        let plan = reopened.current.plan().unwrap();
        for i in 0..2 {
            assert!(model::room_view(&plan, i).is_some());
        }
    }

    #[test]
    fn theater_door_clears_the_living_room_corner_in_preview_and_after_reopening() {
        use super::super::{Draft, save};
        for upstairs in [false, true] {
            let mut draft = Draft::default();
            if upstairs {
                draft.add_floor().unwrap();
            }
            let layout = &mut draft.current;
            let mut d = Drawing::new(layout);
            first_room(&mut d, layout);
            let living = layout.rooms[0];
            d.input(layout, pad(-2, -2));
            d.input(
                layout,
                Input {
                    catalog: true,
                    ..Input::default()
                },
            );
            d.input(layout, a());
            for _ in 0..3 {
                d.input(
                    layout,
                    Input {
                        reset: true,
                        ..Input::default()
                    },
                );
            }
            assert_eq!(d.provisional().unwrap().1, [-2.5, 8.]);
            let preview = d.model_edit(layout).unwrap().plan(layout).unwrap();
            apply(&mut d, layout);
            assert_eq!(layout.rooms[0], living);
            assert_eq!(layout.rooms[1].door_edge, Edge::Front);
            assert_eq!(layout.rooms[1].offset_m, 1.5);
            assert_eq!(layout.plan().unwrap(), preview);
            let loaded = save::read(&save::lines(&draft)).unwrap();
            assert_eq!(loaded, draft);
            assert_eq!(loaded.current.plan().unwrap(), preview);
        }
    }

    #[test]
    fn moving_copying_and_resizing_use_the_same_clear_offset_as_fresh_placement() {
        for upstairs in [false, true] {
            let (mut d, mut l) = setup();
            l.upstairs = upstairs;
            for (lo, hi) in [([-10., 8.], [-6., 12.]), ([-6., 12.], [-2., 15.])] {
                let p = new_room(&l, Rect::between(lo, hi), RoomKind::Living);
                l.rooms.push(p);
            }
            l.plan().unwrap();
            let fresh = preset(&l, [-14., 12.], 0);
            assert_eq!((fresh.door_edge, fresh.offset_m), (Edge::Right, 1.5));
            let mut p = preset(&l, [-8., 4.], 0);
            p.door_edge = Edge::Right;
            p.offset_m = 0.;
            d.mode = Mode::Position(0, p);
            d.input(&l, pad(-6, -8));
            assert_eq!(d.provisional().unwrap().1, [-6., 16.5]);
            let neighbors = l.rooms.clone();
            apply(&mut d, &mut l);
            assert_eq!(l.rooms[..2], neighbors);
            let theater = l.rooms[2];
            assert_eq!(theater.room.floor, fresh.room.floor);

            let mut short = theater;
            short.room.floor.max[0] = -8.;
            short.offset_m = 0.;
            l.rooms[2] = short;
            l.plan().unwrap();
            d.mode = Mode::Resize(2, short, 0);
            d.input(&l, pad(2, 0));
            assert_eq!(d.provisional().unwrap().1, [-6., 16.5]);
            apply(&mut d, &mut l);
            assert_eq!(l.rooms[2], theater);

            let mut original = theater;
            original.room.floor = Rect::between([0., 4.], [8., 10.]);
            original.offset_m = 0.;
            l.rooms[2] = original;
            l.plan().unwrap();
            d.mode = Mode::Move(2, original);
            d.input(&l, pad(-14, -8));
            assert_eq!(d.provisional().unwrap().1, [-6., 16.5]);
            d.input(&l, b());
            assert_eq!(l.rooms[2], original);
            let mut copy = original;
            copy.room.id = free_room_id(&l, original.room.floor);
            d.mode = Mode::Copy(2, copy);
            d.input(&l, pad(-14, -8));
            assert_eq!(d.provisional().unwrap().1, [-6., 16.5]);
            apply(&mut d, &mut l);
            assert_eq!(l.rooms[2], original);
            assert_eq!(l.rooms[3].offset_m, 1.5);
        }
    }

    #[test]
    fn explicit_offsets_and_impossible_walls_are_never_silently_changed() {
        let (mut d, mut l) = setup();
        first_room(&mut d, &mut l);
        let mut p = preset(&l, [-8., 8.], 0);
        p.door_edge = Edge::Front;
        p.offset_m = 2.;
        refit_door(&l, None, &mut p);
        assert_eq!(p.offset_m, 2.);
        l.rooms.push(p);
        d.mode = Mode::Edit(1, p, Tool::Offset);
        d.input(&l, pad(-4, 0));
        assert_eq!(d.provisional().unwrap().1, [-4., 8.]);
        assert!(d.model_edit(&l).is_none());
        p.door_edge = Edge::Rear;
        p.room.floor = Rect::between([-8., 12.], [0., 18.]);
        refit_door(&l, Some(1), &mut p);
        assert_eq!((p.door_edge, p.offset_m), (Edge::Rear, 2.));
        assert!(Change::Place(1, p).plan(&l).is_err());
    }

    #[test]
    fn preset_rotation_commit_and_cancel_preserve_the_cursor_and_existing_rooms() {
        let catalog = Input {
            catalog: true,
            ..Input::default()
        };
        let (mut d, mut l) = setup();
        let anchor = d.cursor();
        d.input(&l, catalog);
        d.input(&l, pad(-1, 0));
        assert_eq!(d.provisional().unwrap().0.spec.kind, RoomKind::Vault);
        d.input(&l, pad(1, 0));
        d.input(&l, a());
        d.input(&l, x());
        d.input(&l, b());
        d.input(&l, b());
        assert_eq!(d.cursor(), anchor);
        assert!(d.provisional().is_none());
        d.input(&l, catalog);
        d.input(&l, a());
        d.input(&l, x());
        apply(&mut d, &mut l);
        let theater = l.rooms[0];
        assert_eq!(theater.room.floor, Rect::between([-8., 4.], [-2., 12.]));
        assert_eq!(theater.door_edge, Edge::Front);
        d.input(&l, catalog);
        d.input(&l, a());
        assert_eq!(d.input(&l, a()), Action::Stay);
        assert!(!d.hint(&l, false).3);
        d.input(&l, pad(8, 0));
        apply(&mut d, &mut l);
        assert_eq!(l.rooms[0], theater);
        assert_ne!(l.rooms[1].room.id, theater.room.id);
    }

    #[test]
    fn oversize_preset_on_a_narrow_floor_is_movable_after_a_turn() {
        let (mut d, mut l) = setup();
        l.house = Rect::between([-3., 0.], [3., 18.]);
        d.at = [-3., 4.];
        d.input(
            &l,
            Input {
                catalog: true,
                ..Input::default()
            },
        );
        d.input(&l, a());
        d.input(&l, pad(1, 0));
        assert!(!d.hint(&l, false).3);
        d.input(&l, x());
        d.input(&l, pad(0, -1));
        let r = d.provisional().unwrap().0.floor;
        assert_eq!(r, Rect::between([-3., 5.], [3., 13.]));
    }

    #[test]
    fn duplicate_previews_a_separate_room_then_commits_the_rotated_door() {
        let (mut draw, mut layout) = setup();
        first_room(&mut draw, &mut layout);
        layout.rooms[0].room.spec.finish = Finish::Walnut;
        let source = layout.rooms[0];
        draw.input(&layout, a());
        draw.input(
            &layout,
            Input {
                catalog: true,
                ..Input::default()
            },
        );
        assert_eq!(draw.cursor(), [-2., 6.]);
        let (copy, center) = draw.provisional().unwrap();
        assert_ne!(copy.id, source.room.id);
        assert_eq!(copy.spec, source.room.spec);
        assert_eq!(center, [0., 6.]);
        draw.input(&layout, x());
        assert_eq!(draw.provisional(), Some((copy, [-2., 4.])));
        let model = draw.model_edit(&layout).unwrap().plan(&layout).unwrap();
        assert_eq!(model.rooms, [source.room, copy]);
        assert_eq!(layout.rooms, [source]);
        apply(&mut draw, &mut layout);
        assert_eq!(layout.plan().unwrap(), model);
        assert_eq!(layout.rooms[0], source);
        assert_eq!(layout.rooms[1].door_edge, Edge::Front);
        assert_eq!(draw.selected(&layout), Some(1));
    }

    #[test]
    fn overlapping_copy_is_blocked_and_cancel_returns_to_its_source() {
        let (mut draw, mut layout) = setup();
        first_room(&mut draw, &mut layout);
        let start = draw.cursor();
        draw.input(&layout, a());
        draw.input(
            &layout,
            Input {
                catalog: true,
                ..Input::default()
            },
        );
        draw.input(&layout, pad(-1, 0));
        assert_eq!(draw.input(&layout, a()), Action::Stay);
        assert!(draw.hint(&layout, false).1.contains("separate"));
        assert!(draw.model_edit(&layout).is_none());
        draw.input(&layout, pad(1, 0));
        draw.input(
            &layout,
            Input {
                reset: true,
                ..Input::default()
            },
        );
        assert_eq!(draw.provisional().unwrap().1, [-2., 8.]);
        assert!(draw.model_edit(&layout).is_some());
        draw.input(&layout, b());
        assert_eq!(draw.cursor(), start);
        assert_eq!(draw.selected(&layout), Some(0));
        assert!(draw.provisional().is_none());
        assert_eq!(layout.rooms.len(), 1);
    }

    #[test]
    fn move_turns_offset_door_and_dimensions_together() {
        let (mut draw, mut layout) = setup();
        first_room(&mut draw, &mut layout);
        layout.rooms[0].room.floor.max[0] += 2.;
        layout.rooms[0].door_edge = Edge::Front;
        layout.rooms[0].offset_m = 0.5;
        let original = layout.rooms[0];
        for (edge, amount) in [
            (Edge::Left, -0.5),
            (Edge::Rear, -0.5),
            (Edge::Right, 0.5),
            (Edge::Front, 0.5),
        ] {
            draw.input(&layout, a());
            draw.input(&layout, a());
            draw.input(&layout, x());
            apply(&mut draw, &mut layout);
            let p = layout.rooms[0];
            assert_eq!((p.door_edge, p.offset_m), (edge, amount));
            assert_eq!(p.room.id, original.room.id);
            if edge == Edge::Left {
                assert_eq!(p.room.floor.max, [-4., 10.]);
            }
        }
        assert_eq!(layout.rooms, [original]);
    }

    #[test]
    fn rotation_stays_on_the_plot_or_refuses_an_impossible_turn() {
        let (_, layout) = setup();
        let mut room = new_room(
            &layout,
            Rect::between([10., 7.], [14., 15.]),
            RoomKind::Study,
        );
        assert!(rotate_room(&mut room, layout.house));
        assert_eq!(room.room.floor, Rect::between([6., 7.], [14., 11.]));
        room.room.floor.min[0] = -12.;
        let original = room;
        assert!(!rotate_room(&mut room, layout.house));
        assert_eq!(room, original);
    }

    #[test]
    fn room_type_previews_before_build_and_does_not_leak_across_cancel() {
        let (mut draw, mut layout) = setup();
        let next = || Input {
            catalog: true,
            ..Input::default()
        };
        draw.input(&layout, a());
        draw.input(&layout, x());
        assert!(draw.hint(&layout, false).1.contains("Empty"));
        draw.input(&layout, b());
        assert!(layout.rooms.is_empty());
        draw.input(&layout, a());
        assert!(draw.hint(&layout, false).1.contains("Living"));
        for key in [pad(1, 0), pad(0, -1)] {
            draw.input(&layout, Input { turn: 1., ..key });
        }
        let corners = draw.preview();
        for &kind in KINDS.iter().skip(1) {
            assert_eq!(draw.input(&layout, next()), Action::Stay);
            let preview = draw.model_edit(&layout).unwrap().plan(&layout).unwrap();
            assert_eq!(preview.rooms[0].spec.kind, kind);
            assert_eq!(draw.preview(), corners);
            assert!(layout.rooms.is_empty());
        }
        draw.input(&layout, next());
        draw.input(&layout, next());
        apply(&mut draw, &mut layout);
        assert_eq!(layout.rooms[0].room.spec.kind, RoomKind::Dining);
    }

    #[test]
    fn door_wall_cycles_before_apply_without_moving_either_corner() {
        let (mut d, mut l) = setup();
        let click = Input {
            reset: true,
            ..Input::default()
        };
        d.input(&l, a());
        d.input(&l, pad(4, -4));
        let corners = d.preview();
        for (wall, marker) in [
            ("Auto", [-4., 6.]),
            ("Front", [-6., 4.]),
            ("Right", [-4., 6.]),
            ("Rear", [-6., 8.]),
            ("Left", [-8., 6.]),
        ] {
            assert!(d.hint(&l, false).1.ends_with(wall));
            assert!(
                d.hint(&l, false)
                    .2
                    .contains(&("RS Click", "C", "Door wall"))
            );
            assert_eq!(d.preview(), corners);
            assert!(d.proposed_door().is_none());
            let plan = d.model_edit(&l).unwrap().plan(&l).unwrap();
            d.settle_preview(&plan);
            assert_eq!(d.proposed_door(), Some(marker));
            assert_eq!(d.input(&l, click), Action::Stay);
            assert!(l.rooms.is_empty());
        }
        assert!(d.hint(&l, false).1.ends_with("Door Auto"));
        d.input(&l, click);
        // Apply immediately, before the deferred model has loaded.
        apply(&mut d, &mut l);
        assert_eq!(l.rooms[0].door_edge, Edge::Front);
        assert_eq!(d.input(&l, click), Action::Redo);
    }

    #[test]
    fn exterior_door_choice_is_rejected_until_changed_and_cancel_resets_to_auto() {
        let (mut d, mut l) = setup();
        let click = Input {
            reset: true,
            ..Input::default()
        };
        d.input(&l, a());
        d.input(&l, pad(4, 4));
        let automatic = d.model_edit(&l).unwrap().plan(&l).unwrap();
        d.input(&l, click);
        assert!(!d.hint(&l, false).3);
        assert!(d.hint(&l, false).0.contains("Front door"));
        assert!(d.model_edit(&l).is_none());
        assert_eq!(d.input(&l, a()), Action::Stay);
        assert!(l.rooms.is_empty());
        d.input(&l, click);
        assert!(d.hint(&l, false).3);
        d.input(&l, click);
        d.settle_preview(&automatic);
        assert!(d.proposed_door().is_none());
        assert_eq!(d.input(&l, b()), Action::Stay);
        d.input(&l, a());
        d.input(&l, pad(4, 4));
        assert!(d.hint(&l, false).1.ends_with("Door Auto"));
        apply(&mut d, &mut l);
        assert_eq!(l.rooms[0].door_edge, Edge::Right);
    }

    #[test]
    fn reset_requests_redo_only_while_browsing_and_yields_to_back_and_undo() {
        let (mut d, l) = setup();
        let redo = Input {
            reset: true,
            ..Input::default()
        };
        let prompt = ("RS Click", "C", "Redo");
        assert!(!d.hint(&l, false).2.contains(&prompt));
        assert!(d.hint(&l, true).2.contains(&prompt));
        assert_eq!(d.input(&l, redo), Action::Redo);
        assert_eq!(d.input(&l, Input { reset: true, ..x() }), Action::Undo);
        assert_eq!(d.input(&l, Input { reset: true, ..b() }), Action::Exit);
        d.input(&l, a());
        let preview = d.preview();
        assert!(!d.hint(&l, true).2.contains(&prompt));
        assert_eq!(d.input(&l, redo), Action::Stay);
        assert_eq!(d.preview(), preview);
    }

    #[test]
    fn pad_taps_and_stick_flicks_reach_both_boundaries() {
        let (mut d, l) = setup();
        let flick = Input {
            movement: [1., 0.],
            ..Input::default()
        };
        for _ in 0..90 {
            d.input(&l, flick);
        }
        assert_eq!(d.cursor(), [-4., 4.]);
        d.input(&l, Input::default());
        d.input(&l, flick);
        d.input(&l, pad(-1, 1));
        assert_eq!(d.cursor(), [-1., 3.]);
        d.input(&l, pad(60, -60));
        assert_eq!(d.cursor(), l.house.max);
        d.input(&l, pad(-60, 60));
        assert_eq!(d.cursor(), l.house.min);
        d.input(&l, a());
        d.input(&l, pad(2, -2));
        assert_eq!(d.input(&l, a()), Action::Stay);
        assert!(!d.hint(&l, false).3);
        assert_eq!(d.input(&l, b()), Action::Stay);
        assert_eq!(d.cursor(), l.house.min);
        assert_eq!(d.input(&l, b()), Action::Exit);
    }

    #[test]
    fn new_room_shifts_its_door_past_a_t_junction_on_the_only_interior_wall() {
        let (mut d, mut l) = setup();
        d.input(&l, pad(2, 0));
        d.input(&l, a());
        d.input(&l, pad(4, -5));
        apply(&mut d, &mut l);
        assert_eq!(l.rooms[0].room.floor, Rect::between([-6., 4.], [-2., 9.]));

        d.input(&l, pad(-28, 18));
        d.input(&l, a());
        d.input(&l, pad(8, -18));
        apply(&mut d, &mut l);
        let p = l.rooms[1];
        assert_eq!(p.room.floor, Rect::between([-14., 0.], [-6., 18.]));
        assert_eq!(p.door_edge, Edge::Right);
        assert_eq!(p.offset_m, 1.);

        l.rooms[1].offset_m = 0.;
        assert_eq!(
            l.plan().unwrap_err(),
            LayoutError::DoorSpace(Entrance::Room(p.room.id))
        );
    }

    /// Two floors whose stairs fit in one place only, of oak or of steel. A
    /// room at x = 3 with its door on the left at y = 5.5 or 6 closes it, and
    /// leaves it open 1 m to the right.
    fn tight(width: u8) -> super::super::Draft {
        let mut draft = super::super::Draft {
            current: Layout::blank(width, 13, Design::default().garage),
            ..Default::default()
        };
        let side = f32::from(width) * 0.5;
        // The view from the front door already ends at this room, or the
        // stairs would stand in it.
        let floor = Rect::between([-side, 3.], [0., 13.]);
        let mut salon = new_room(&draft.current, floor, RoomKind::Living);
        salon.door_edge = Edge::Front;
        draft.current.rooms.push(salon);
        draft.current.garden_x = side - 3.;
        draft.add_floor().unwrap();
        let spec = |kind| RoomSpec {
            kind,
            finish: Finish::Oak,
            door: RoomDoor::Single,
        };
        let mut library = new_room(
            &draft.current,
            Rect::between([-side, 0.], [-2., 13.]),
            RoomKind::Library,
        );
        library.room.spec = spec(RoomKind::Library);
        library.door_edge = Edge::Right;
        draft.current.rooms.push(library);
        let floor = Rect::between([4., 0.], [side, 3.]);
        let mut gym = new_room(&draft.current, floor, RoomKind::Gym);
        gym.room.spec = spec(RoomKind::Gym);
        gym.door_edge = Edge::Left;
        draft.current.rooms.push(gym);
        let floor = Rect::between([-2., 10.], [side, 13.]);
        let mut study = new_room(&draft.current, floor, RoomKind::Study);
        study.room.spec = spec(RoomKind::Study);
        // Its door is in the middle of the house.
        (study.door_edge, study.offset_m) = (Edge::Front, -floor.center()[0]);
        draft.current.rooms.push(study);
        draft
    }

    #[test]
    fn upstairs_dining_suggests_the_actual_tap_without_blocking_apply() {
        use super::super::{Flights, Preview, Site, save};
        let mut draft = tight(20);
        let layout = &draft.current;
        let others = layout.rooms.clone();
        let dining = compact(layout, [3., 3.], RoomKind::Dining);
        assert_eq!(dining.door_edge, Edge::Left);
        let plan = layout.plan().unwrap();
        let flights = Flights::prepare(&draft, &plan, None).unwrap();
        let mut d = Drawing::new(layout);
        d.refresh_fit(&plan);
        d.mode = Mode::Position(3, dining);
        let site = Site {
            floor: [0.; 3],
            yaw: 0.,
        };
        let mut view = Preview::default();
        for now in [0, 349] {
            view.settle(&flights, site, &draft, &plan, Some(&mut d), now);
            assert!(d.stair_hint().is_none());
            assert!(d.stairs.outline.is_none());
        }
        view.settle(&flights, site, &draft, &plan, Some(&mut d), 350);
        let blocked = view.flight.unwrap().unwrap_err();
        assert_eq!(blocked.level, 1);
        assert_eq!(
            blocked.issue,
            flight::Issue::Door(Entrance::Room(dining.room.id))
        );
        assert_eq!(
            blocked.advice(),
            "Move the dining room door for the stairs."
        );
        assert_eq!(
            d.stair_hint().as_deref(),
            Some("Left door  ·  Move 1 m right for stairs.")
        );
        let guide = d.stair_outline(1, Err(blocked)).unwrap();
        assert!(d.stair_outline(0, Err(blocked)).is_none());
        assert!(d.stair_outline(1, flights.view(1)).is_none());
        let mut unrelated = blocked;
        unrelated.issue = flight::Issue::Room(others[0].room.id);
        assert!(d.stair_outline(1, Err(unrelated)).is_none());
        let mut cancelled = d.clone();
        cancelled.input(layout, b());
        assert!(cancelled.stair_outline(1, Err(blocked)).is_none());
        assert!(d.hint(layout, false).3);
        assert_eq!(d.preview(), Some(dining.room.floor));
        assert_eq!(layout.rooms, others);
        d.check_stairs(layout, 351, 1, Some(blocked), |_| {
            panic!("repeated a verified step")
        });

        // A plan without a route is still editable and can be saved.
        let Action::Apply(manual) = d.clone().input(layout, a()) else {
            panic!()
        };
        assert_eq!(manual.rooms[..3], others);
        assert_eq!(manual.rooms[3..], [dining]);
        assert!(flights.with_plan(1, &manual.plan().unwrap()).is_err());
        d.input(layout, pad(1, 0));
        assert!(d.stair_hint().is_none());
        assert!(d.stair_outline(1, Err(blocked)).is_none());
        for now in [351, 701] {
            view.settle(&flights, site, &draft, &plan, Some(&mut d), now);
        }
        let ends = view.flight.unwrap().unwrap();
        assert_eq!(Some(guide), ends.down);
        let Action::Apply(corrected) = d.input(layout, a()) else {
            panic!()
        };
        assert_eq!(
            corrected.rooms[3].room.floor,
            Rect::between([4., 3.], [10., 8.])
        );
        assert_eq!(corrected.rooms[3].offset_m, dining.offset_m);
        draft.current = corrected;
        let plan = draft.current.plan().unwrap();
        let applied = Flights::prepare(&draft, &plan, None).unwrap();
        assert_eq!(applied.view(1), Ok(ends));
        let lines = save::lines(&draft);
        // Its middle is 5.5 m from the street in a house 13 m deep.
        let line = &lines[2];
        assert!(
            line.ends_with(" front 4 3 10 8 dining oak double left 0"),
            "{line}"
        );
        let reopened = save::read(&lines).unwrap();
        assert_eq!(reopened, draft);
        assert_eq!(save::lines(&reopened), lines);
    }

    #[test]
    fn second_aquarium_marks_the_blocked_door_even_without_a_legal_tap() {
        use super::super::{Flights, desk::sheet};
        let draft = tight(20);
        let layout = &draft.current;
        let others = layout.rooms.clone();
        let plan = layout.plan().unwrap();
        let flights = Flights::prepare(&draft, &plan, None).unwrap();
        let p = compact(layout, [3., 4.], RoomKind::Aquarium);
        let preview = Change::Copy(p).plan(layout).unwrap();
        let blocked = flights.with_plan(1, &preview).unwrap_err();
        assert_eq!(
            blocked.issue,
            flight::Issue::Door(Entrance::Room(p.room.id))
        );
        let guide = flights.view(1).unwrap().down.unwrap();
        let reserve = [guide.min[0], guide.min[1], guide.max[0], guide.max[1]];
        for mode in [Mode::Presets(1, p), Mode::Position(1, p), Mode::Copy(0, p)] {
            let mut d = Drawing::new(layout);
            d.refresh_fit(&plan);
            d.mode = mode;
            assert!(d.stair_outline(1, Err(blocked)).is_none());
            for now in 350..354 {
                // Simulate the model budget vetoing every candidate.
                d.check_stairs(layout, now, 1, Some(blocked), |_| None);
                let panel = sheet(&d, &draft, &plan, true, Err(blocked), None);
                assert_eq!(panel.landing, Some(reserve));
                assert!(panel.stair_up.is_none() && panel.stair_down.is_none());
                assert!(d.stair_hint().is_none());
            }
            assert!(d.stair_outline(1, flights.view(1)).is_none());
            d.input(layout, b());
            assert!(d.stair_outline(1, Err(blocked)).is_none());
        }
        assert_eq!(layout.rooms, others);
    }

    #[test]
    fn carousel_and_saved_room_show_the_same_reserve_without_building_stairs() {
        use super::super::{Flights, Preview, Site, desk::sheet};
        // A dining room of 8 m stands at 3 m and still has 1 m to its right.
        let mut draft = tight(24);
        let layout = &draft.current;
        let others = layout.rooms.clone();
        let plan = layout.plan().unwrap();
        let flights = Flights::prepare(&draft, &plan, None).unwrap();
        let site = Site {
            floor: [0.; 3],
            yaw: 0.,
        };
        let mut view = Preview::default();
        let mut d = Drawing::new(layout);
        d.refresh_fit(&plan);
        d.at = [3., 3.];
        d.input(
            layout,
            Input {
                catalog: true,
                ..Input::default()
            },
        );
        for _ in 0..3 {
            d.input(layout, pad(1, 0));
        }
        assert!(matches!(d.mode, Mode::Presets(3, _)));
        for now in [0, 349] {
            view.settle(&flights, site, &draft, &plan, Some(&mut d), now);
            assert!(d.stair_hint().is_none());
        }
        view.settle(&flights, site, &draft, &plan, Some(&mut d), 350);
        let blocked = view.flight.unwrap().unwrap_err();
        let guide = d.stair_outline(1, Err(blocked)).unwrap();
        let carousel = sheet(&d, &draft, &plan, true, Err(blocked), None);
        let reserve = [guide.min[0], guide.min[1], guide.max[0], guide.max[1]];
        assert_eq!(carousel.landing, Some(reserve));
        assert!(carousel.stair_up.is_none() && carousel.stair_down.is_none());
        assert!(
            sheet(&d, &draft, &plan, false, Err(blocked), None)
                .landing
                .is_none()
        );
        let detail = d.stair_hint().expect("a step for the preset");
        assert!(detail.contains("Position") && detail.contains("1 m right"));
        assert!(detail.chars().count() <= 50);
        assert_eq!(layout.rooms, others);
        let mut changed = d.clone();
        changed.input(layout, pad(-1, 0));
        assert!(changed.stair_hint().is_none());
        assert!(changed.stair_outline(1, Err(blocked)).is_none());
        let pieces = view.views.as_ref().unwrap().open.len();
        d.input(layout, a());
        assert_eq!(
            d.stair_hint().as_deref(),
            Some("Left door  ·  Move 1 m right for stairs.")
        );
        assert!(!view.settle(&flights, site, &draft, &plan, Some(&mut d), 351));
        assert_eq!(view.views.as_ref().unwrap().open.len(), pieces);
        assert_eq!(d.stair_outline(1, Err(blocked)), Some(guide));

        // Apply the obstructed plan. A reopened drawing has no edit to
        // debounce and no provisional parts to rebuild.
        apply(&mut d, &mut draft.current);
        assert!(d.stair_hint().is_none());
        let layout = &draft.current;
        let plan = layout.plan().unwrap();
        let flights = Flights::prepare(&draft, &plan, None).unwrap();
        assert_eq!(flights.view(1), Err(blocked));
        let mut d = Drawing::new(layout);
        d.refresh_fit(&plan);
        d.at = [6., 8.];
        let mut view = Preview::default();
        for now in [1000, 1349] {
            view.settle(&flights, site, &draft, &plan, Some(&mut d), now);
            assert_eq!(d.stairs.next, 0);
            assert!(d.stair_hint().is_none());
        }
        assert!(!view.settle(&flights, site, &draft, &plan, Some(&mut d), 1350));
        assert!(view.views.is_none() && view.edit.is_none() && view.flight.is_none());
        let browse = sheet(&d, &draft, &plan, true, flights.view(1), None);
        assert_eq!(browse.landing, carousel.landing);
        assert!(browse.stair_up.is_none() && browse.stair_down.is_none());
        assert_eq!(
            d.stair_hint().as_deref(),
            Some("Edit room  ·  Move 1 m right for stairs.")
        );
        assert_eq!(d.stair_outline(1, flights.view(1)), Some(guide));
        d.input(layout, pad(-1, 0));
        d.check_stairs(layout, 1351, 1, Some(blocked), |_| {
            panic!("repeated inside room")
        });
        assert_eq!(d.stair_outline(1, flights.view(1)), Some(guide));
        let mut edge = d.clone();
        edge.input(layout, pad(-2, 0));
        assert!(edge.selected(layout).is_none());
        assert!(edge.stair_hint().is_none());
        assert!(edge.stair_outline(1, flights.view(1)).is_none());
        assert!(
            sheet(&edge, &draft, &plan, true, Err(blocked), None)
                .landing
                .is_none()
        );
        edge.check_stairs(layout, 1352, 1, Some(blocked), |_| panic!("wall"));
        assert!(edge.stairs.browse_idle);
        edge.input(layout, pad(1, 0));
        edge.check_stairs(layout, 1353, 1, Some(blocked), |_| panic!("settling"));
        assert!(!edge.stairs.browse_idle && edge.stairs.due == 1703);
        let mut resolved = d.clone();
        resolved.check_stairs(layout, 1352, 1, None, |_| panic!("clear route"));
        assert!(resolved.stair_hint().is_none());
        let mut undo = d.clone();
        assert_eq!(undo.input(layout, x()), Action::Undo);
        assert!(undo.stair_hint().is_none());
        let mut other = d.clone();
        other.check_stairs(layout, 1352, 0, Some(blocked), |_| panic!("other level"));
        assert!(other.stair_hint().is_none());
        d.input(layout, a());
        d.input(layout, a());
        d.input(layout, pad(1, 0));
        let Action::Apply(corrected) = d.input(layout, a()) else {
            panic!()
        };
        let ends = flights.with_plan(1, &corrected.plan().unwrap());
        assert_eq!(ends.unwrap().down, Some(guide));
        assert_eq!(corrected.rooms[3].room.floor.min, [4., 3.]);
    }

    fn blocked_room(id: RoomId) -> Option<Blocked> {
        Some(Blocked {
            level: 1,
            issue: flight::Issue::Room(id),
            kind: None,
            place: None,
        })
    }

    #[test]
    fn stair_advice_does_not_select_one_run_from_a_middle_floor_pair() {
        let (mut d, layout) = setup();
        let p = preset(&layout, [3., 6.], 3);
        d.mode = Mode::Position(3, p);
        let pair = Ends {
            up: Some(Rect::between([-2.59, 3.11], [-0.61, 9.35])),
            down: Some(Rect::between([0.61, 3.349], [2.59, 8.09])),
        };
        d.check_stairs(&layout, 0, 1, blocked_room(p.room.id), |_| Some(pair));
        assert!(d.stair_hint().is_some());
        assert!(d.stairs.outline.is_none());
    }

    #[test]
    fn stair_hints_stop_at_four_rejected_moves_and_clear_on_cancel() {
        let (mut d, layout) = setup();
        let p = preset(&layout, [3., 6.], 3);
        d.mode = Mode::Copy(0, p);
        for i in 1..=4 {
            let mut calls = 0;
            d.check_stairs(&layout, 0, 1, blocked_room(p.room.id), |_| {
                calls += 1;
                None // A hidden floor or miniature budget vetoes the suggestion.
            });
            assert!(calls <= 1);
            assert_eq!(d.stairs.next, i);
            assert!(d.stair_hint().is_none());
            assert!(d.stairs.outline.is_none());
        }
        d.check_stairs(&layout, 0, 1, blocked_room(p.room.id), |_| {
            panic!("repeated a completed search")
        });
        d.input(&layout, b());
        assert_eq!(d.stairs.next, 0);
        assert!(d.stair_hint().is_none());
    }

    #[test]
    fn a_blocked_front_hall_reports_the_reserve_and_keeps_apply_blocked() {
        use super::super::{Draft, Preview, Site};
        let mut draft = Draft::default();
        draft.add_floor().unwrap();
        let layout = &draft.current;
        let mut d = Drawing::new(layout);
        d.mode = Mode::Position(1, preset(layout, [-3., 1.], 1));
        let site = Site {
            floor: [0.; 3],
            yaw: 0.,
        };
        let plan = layout.plan().unwrap();
        let mut view = Preview::default();
        for now in [0, 350, 351, 352, 353] {
            view.update(site, &draft, &plan, Some(&mut d), now);
        }
        let hint = d.stair_hint().unwrap();
        assert_eq!(hint, "Stair landing  ·  X -1.25 to 1.25, Y 1 to 3 m");
        assert!(hint.chars().count() <= 50);
        assert!(!d.hint(layout, false).3);
        assert_eq!(d.input(layout, a()), Action::Stay);
        d.block_preview("This combination does not fit the table.");
        assert!(d.stair_hint().is_none());
    }

    /// The player sends the books to a wall and wants the most glass in it. The
    /// desk says which of the two goes first at the second choice, before any
    /// house is built.
    #[test]
    fn the_most_glass_and_a_chosen_wall_are_told_apart_at_once() {
        let (mut d, mut layout) = setup();
        let Rect { min, max } = layout.house;
        let rear = |x: f32, kind| {
            let floor = Rect::between([x, max[1] - 6.], [x + 6., max[1]]);
            let mut p = new_room(
                &Layout::blank(28, 18, Design::default().garage),
                floor,
                kind,
            );
            p.choice.feature = Feature::On(Edge::Rear);
            p
        };
        let mut say = |layout: &Layout, mode| {
            d.mode = mode;
            let (_, detail, _, valid) = d.hint(layout, false);
            assert!(valid && detail.chars().count() <= 48, "{detail}");
            detail
        };
        let garden = 1;
        for kind in [RoomKind::Library, RoomKind::Dining, RoomKind::Kitchen] {
            let p = rear(min[0], kind);
            layout.rooms = vec![p];
            for amount in [Windows::Auto, Windows::None, Windows::Some] {
                layout.windows[garden] = amount;
                let edit = Mode::Edit(0, p, Tool::Feature);
                assert_eq!(say(&layout, edit), feature_note(&p));
                assert_eq!(say(&layout, Mode::Walls(garden)), windows_note(amount));
            }
            // The glass comes second.
            layout.windows[garden] = Windows::Most;
            let said = say(&layout, Mode::Walls(garden));
            assert_eq!(
                said,
                format!("{} furniture moves to another wall.", room_label(kind))
            );
            assert_eq!(say(&layout, Mode::Walls(0)), windows_note(Windows::Auto));
            // The wall comes second.
            assert_eq!(say(&layout, Mode::Edit(0, p, Tool::Feature)), GLASS_FIRST);
            // An inside wall has no glass, and neither do these want one.
            for (edge, amount) in [
                (Feature::On(Edge::Front), Furniture::Auto),
                (Feature::Auto, Furniture::Auto),
                (Feature::On(Edge::Rear), Furniture::None),
            ] {
                let mut p = p;
                (p.choice.feature, p.choice.furniture) = (edge, amount);
                layout.rooms = vec![p];
                let said = say(&layout, Mode::Walls(garden));
                assert_eq!(said, windows_note(Windows::Most));
                assert_eq!(
                    say(&layout, Mode::Edit(0, p, Tool::Feature)),
                    feature_note(&p)
                );
            }
        }
        layout.rooms = vec![
            rear(min[0], RoomKind::Library),
            rear(min[0] + 8., RoomKind::Dining),
        ];
        let said = say(&layout, Mode::Walls(garden));
        assert_eq!(said, "Furniture of 2 rooms moves to other walls.");
        // A bed or a sofa stands before the glass as before.
        layout.rooms = vec![rear(min[0], RoomKind::Bedroom)];
        assert_eq!(
            say(&layout, Mode::Walls(garden)),
            windows_note(Windows::Most)
        );
    }

    fn quiet_hint(d: &mut Drawing, draft: &super::super::Draft) -> String {
        use super::super::{Flights, Preview, Site};
        let site = Site {
            floor: [0.; 3],
            yaw: 0.,
        };
        let plan = draft.current.plan().unwrap();
        let flights = Flights::prepare(draft, &plan, None).unwrap();
        let mut view = Preview::default();
        for now in [0, 349, 350, 351, 352, 353, 354] {
            view.settle(&flights, site, draft, &plan, Some(d), now);
            if now < 350 {
                assert!(!d.hint(&draft.current, false).1.contains("Extend"));
            }
        }
        // Completed and unsuccessful searches are both stable at rest.
        d.check_resize(&draft.current, 1000, |_, _| panic!("repeated resize check"));
        let (_, detail, _, valid) = d.hint(&draft.current, false);
        assert!(valid && detail.chars().count() <= 50, "{detail}");
        detail
    }

    #[test]
    fn furniture_advice_survives_apply_and_reopen_then_clears_on_resize() {
        use super::super::{Draft, save};
        use RoomKind::*;
        // One metre less is too small. A screen of 3.09 m keeps 0.195 m on
        // each side and the tank stand is 3.60 m wide. The door takes 1.30 m
        // of the depth, so 1.70 m remain for a reading corner of 2.2 m. A
        // round table with two chairs is 2.64 m long. A room of 3 x 4 m has
        // 2.61 m for it across and 2.51 m behind the door.
        for (kind, width, depth, step) in [
            (Cinema, 4., 6., [1, 0]),
            (Aquarium, 4., 6., [1, 0]),
            (Library, 4., 4., [0, 1]),
            (Dining, 4., 4., [1, 0]),
        ] {
            let mut draft = Draft::default();
            draft.add_floor().unwrap();
            let mut p = match kind {
                Aquarium | Dining => compact(&draft.current, [-8., 4.], kind),
                _ => preset(
                    &draft.current,
                    [-8., 4.],
                    PRESETS.iter().position(|r| r.spec.kind == kind).unwrap(),
                ),
            };
            p.room.floor = Rect::between([-8., 4.], [-8. + width, 4. + depth]);
            p.door_edge = Edge::Front;
            p.offset_m = 0.;
            draft.current.rooms.push(p);

            let start_resize = |l: &Layout| {
                let mut d = Drawing::new(l);
                d.refresh_fit(&l.plan().unwrap());
                d.center(l.house, l.rooms[0].room.floor);
                assert_eq!(d.selected(l), Some(0));
                for key in [a(), pad(0, 1), a()] {
                    assert_eq!(d.input(l, key), Action::Stay);
                }
                assert!(matches!(d.mode, Mode::Resize(..)));
                d
            };
            let mut d = start_resize(&draft.current);
            let [dx, dy] = step;
            d.input(&draft.current, pad(-dx, dy));
            let small = d
                .model_edit(&draft.current)
                .unwrap()
                .plan(&draft.current)
                .unwrap();
            d.settle_preview(&small);
            let (_, message, _, valid) = d.hint(&draft.current, false);
            assert!(valid && message.contains("empty"), "{kind:?} {message}");
            assert!(message.contains("Enlarge the room"), "{kind:?} {message}");
            let verified = quiet_hint(&mut d, &draft);
            let remedy = match kind {
                Library => "Extend rear wall 1 m",
                _ => "Extend right wall 1 m",
            };
            assert!(verified.contains(remedy), "{kind:?} {verified}");
            // Saving an unfurnished room is intentional and allowed.
            apply(&mut d, &mut draft.current);
            let mut reopened = save::read(&save::lines(&draft)).unwrap();
            assert_eq!(reopened.current.plan().unwrap(), small);
            assert_eq!(reopened.level(), 1);
            let l = &reopened.current;
            let mut browse = Drawing::new(l);
            browse.refresh_fit(&small);
            browse.center(l.house, l.rooms[0].room.floor);
            assert_eq!(browse.hint(l, false).1, message);
            assert_eq!(quiet_hint(&mut browse, &reopened), verified);
            let mut d = start_resize(l);
            assert_eq!(quiet_hint(&mut d, &reopened), verified);
            let l = &mut reopened.current;
            d.input(l, pad(dx, -dy));
            let large = d.model_edit(l).unwrap().plan(l).unwrap();
            d.settle_preview(&large);
            assert!(d.omitted.is_none(), "{kind:?}");
            assert!(d.hint(l, false).3);
            apply(&mut d, l);
            assert_eq!(l.rooms[0], p);
            // After an edit, undo or redo the cursor must use the new floor.
            browse.refresh_fit(&large);
            assert!(!browse.hint(l, false).1.contains("empty"));
            let saved_again = save::read(&save::lines(&reopened)).unwrap();
            assert_eq!(saved_again.current.plan().unwrap(), large);
            assert!(saved_again.layouts().next().unwrap().rooms.is_empty());
        }
    }

    #[test]
    fn resize_hint_keeps_the_active_stair_and_only_moves_the_selected_corner() {
        use super::super::{Draft, Flights};
        let mut draft = Draft::default();
        draft.add_floor().unwrap();
        let mut p = preset(&draft.current, [3., 4.], 0);
        // The screen fits 4 m, but not 3 m.
        p.room.floor = Rect::between([3.5, 4.], [7.5, 10.]);
        p.door_edge = Edge::Front;
        p.offset_m = 0.;
        draft.current.rooms.push(p);
        let layout = &draft.current;
        let original = layout.plan().unwrap();
        let flights = Flights::prepare(&draft, &original, None).unwrap();
        p.room.floor.max[0] -= 1.;
        let mut d = Drawing::new(layout);
        d.refresh_fit(&original);
        d.mode = Mode::Resize(0, p, 1);
        let small = Change::Place(0, p).plan(layout).unwrap();
        let prior = flights.with_plan(1, &small).unwrap();
        // Growing to the left fits the furniture but reroutes the stair.
        let mut left = p;
        left.room.floor.min[0] -= 1.;
        let wider = Change::Place(0, left).plan(layout).unwrap();
        assert_eq!(fit_checker(&wider)(&left.room), None);
        assert_ne!(flights.with_plan(1, &wider).unwrap(), prior);
        assert!(quiet_hint(&mut d, &draft).contains("Enlarge the room"));
        // The right corner can recover the original plan in one step.
        d.input(layout, x());
        d.input(layout, x());
        assert!(quiet_hint(&mut d, &draft).contains("Extend right wall 1 m"));
        d.input(layout, x());
        assert!(!d.hint(layout, false).1.contains("Extend"));
        assert_eq!(layout.plan().unwrap(), original);
    }

    #[test]
    fn freehand_resize_hint_follows_the_rotated_door_and_preserves_the_anchor() {
        let draft = super::super::Draft::default();
        let layout = &draft.current;
        let mut d = Drawing::new(layout);
        let anchor = d.at;
        d.mode = Mode::Draw(anchor, RoomKind::Aquarium, Some(Edge::Left));
        d.at = [-2., 7.];
        let before = d.at;
        assert!(quiet_hint(&mut d, &draft).contains("Extend rear wall 1 m"));
        assert_eq!(d.at, before);
        assert!(layout.rooms.is_empty());
        d.input(layout, pad(0, -1));
        assert!(d.advice.is_none());
        let edit = d.model_edit(layout).unwrap();
        let (next, plan) = edit.checked(layout, Layout::plan).unwrap();
        assert_eq!(next.rooms[0].room.floor, Rect::between(anchor, [-2., 8.]));
        assert_eq!(next.rooms[0].door_edge, Edge::Left);
        assert_eq!(fit_checker(&plan)(&plan.rooms[0]), None);
    }

    #[test]
    fn resize_does_not_recommend_clamping_a_saved_door_offset() {
        let (mut d, mut layout) = setup();
        let mut p = compact(&layout, [-8., 4.], RoomKind::Aquarium);
        p.room.floor = Rect::between([-8., 4.], [-4.5, 10.]);
        p.door_edge = Edge::Front;
        p.offset_m = 0.625;
        layout.rooms.push(p);
        d.refresh_fit(&layout.plan().unwrap());
        d.mode = Mode::Resize(0, p, 0);
        assert_eq!(d.resize_source(&layout), Some(Change::Place(0, p)));
        // Growing at the rear would clamp the offset along the front.
        // A right extension leaves the original door setting intact.
        let mut tried = 0;
        for now in [0, 350, 351, 352, 353, 354] {
            d.check_resize(&layout, now, |next, _| {
                tried += 1;
                assert_eq!(next.rooms[0].offset_m, 0.625);
                false
            });
        }
        assert_eq!(tried, 1);
        assert!(d.advice.as_ref().unwrap().step.is_none());
        assert_eq!(layout.rooms[0], p);
    }

    #[test]
    fn rejected_resize_is_cached_and_the_cursor_cannot_inherit_another_rooms_hint() {
        let (mut d, mut layout) = setup();
        layout.garage.side = Side::Left;
        let mut p = compact(&layout, [8., 4.], RoomKind::Aquarium);
        p.room.floor = Rect::between([11., 4.], [14., 10.]);
        p.door_edge = Edge::Front;
        p.offset_m = 0.;
        layout.rooms.push(p);
        d.refresh_fit(&layout.plan().unwrap());
        d.center(layout.house, p.room.floor);
        let mut attempts = 0;
        for now in [0, 349, 350, 351, 352, 353, 500, 1000] {
            d.check_resize(&layout, now, |next, _| {
                // The right wall is on the facade and extra depth cannot
                // fix the narrow stand. The model rejects the one option.
                attempts += 1;
                assert_eq!(next.rooms[0].room.floor.min[0], 10.);
                false
            });
        }
        assert_eq!(attempts, 1);
        assert!(d.hint(&layout, false).1.contains("Enlarge the room"));
        d.at = [0., 4.];
        d.check_resize(&layout, 1100, |_, _| unreachable!());
        assert!(d.advice.is_none());
        d.center(layout.house, p.room.floor);
        for now in [1200, 1550, 1551, 1552] {
            d.check_resize(&layout, now, |_, _| true);
        }
        assert!(d.hint(&layout, false).1.contains("Extend left wall 1 m"));
        d.at = [0., 4.];
        d.check_resize(&layout, 1600, |_, _| unreachable!());
        assert!(!d.hint(&layout, false).1.contains("Extend"));
    }

    #[test]
    fn shared_door_explains_missing_seating_without_blocking_placement() {
        let (mut d, mut layout) = setup();
        let sample = Layout::from_design(&Design::default()).unwrap();
        let mut cinema = sample.rooms[0];
        cinema.room.spec.kind = RoomKind::Cinema;
        cinema.room.spec.door = RoomDoor::Double;
        // From 6.5 m on the screen has a place between the two doors.
        cinema.room.floor = Rect::between([-8., 4.], [-2., 10.]);
        cinema.door_edge = Edge::Right;
        cinema.offset_m = 0.;
        layout.rooms.push(cinema);
        let mut next = sample.rooms[1];
        next.room.floor = Rect::between([-12., 4.], [-8., 10.]);
        next.room.spec.kind = RoomKind::Empty;
        next.room.spec.door = RoomDoor::Single;
        next.door_edge = Edge::Right;
        next.offset_m = 0.;
        d.mode = Mode::Copy(0, next);
        d.settle_preview(&d.model_edit(&layout).unwrap().plan(&layout).unwrap());
        let (_, detail, _, valid) = d.hint(&layout, false);
        assert!(valid && detail.contains("Theater empty"), "{detail}");
        assert!(matches!(d.confirm(&layout), Action::Apply(_)));
        assert!(d.omitted.is_none());
        assert_eq!(layout.rooms.len(), 1);
    }

    #[test]
    fn deep_wing_shifts_the_preview_and_built_door_past_a_parallel_wall() {
        let (mut d, mut l) = setup();
        d.input(&l, pad(3, 0));
        d.input(&l, a());
        d.input(&l, pad(4, -10));
        apply(&mut d, &mut l);
        assert_eq!(l.rooms[0].room.floor, Rect::between([-5., 4.], [-1., 14.]));
        d.input(&l, pad(-28, 18));
        d.input(&l, a());
        d.input(&l, pad(8, -18));
        let plan = d.model_edit(&l).unwrap().plan(&l).unwrap();
        d.settle_preview(&plan);
        assert_eq!(d.proposed_door(), Some([-6., 15.]));
        assert_eq!(l.rooms.len(), 1);
        apply(&mut d, &mut l);
        assert_eq!(l.rooms.len(), 2);
        assert_eq!(l.rooms[1].door_edge, Edge::Right);
        assert_eq!(l.rooms[1].offset_m, 6.);
        assert_eq!(l.plan().unwrap().doors, plan.doors);

        // The old midpoint still has to fail the access check.
        l.rooms[1].offset_m = 0.;
        assert_eq!(
            l.plan().unwrap_err(),
            LayoutError::NoPath(Entrance::Room(l.rooms[1].room.id))
        );
    }

    #[test]
    fn alternate_offsets_respect_both_ends_and_skip_walkable_gaps() {
        use Destination::*;
        let (_, l) = setup();
        let wall = Span::new(Axis::X, 4., -9., 9.);
        let options = |gap: f32, left: f32, right: f32| {
            let room = new_room(
                &l,
                Rect::between([left, 4. + gap], [right, 10.]),
                RoomKind::Kitchen,
            );
            openings(wall, RoomDoor::Single, &[room])
        };
        assert_eq!(
            options(1., -5., 5.),
            [(OpenFloor, 0.), (PastNarrowGap, 6.), (PastNarrowGap, -6.)]
        );
        assert_eq!(options(1.5, -5., 5.), [(OpenFloor, 0.)]);
        assert_eq!(options(0.5, -9., 9.), [(OpenFloor, 0.)]);
        assert_eq!(
            options(1., -9., 4.5),
            [(OpenFloor, 0.), (PastNarrowGap, 5.5)]
        );
    }

    #[test]
    fn new_room_connects_to_the_hall_instead_of_duplicating_a_shared_door() {
        let (mut d, mut l) = setup();
        d.input(&l, pad(2, 0));
        d.input(&l, a());
        d.input(&l, pad(4, -10));
        apply(&mut d, &mut l);
        d.input(&l, a());
        d.input(&l, pad(2, 4));
        apply(&mut d, &mut l);
        assert_eq!(l.rooms[0].room.floor, Rect::between([-6., 4.], [-2., 14.]));
        assert_eq!(l.rooms[0].door_edge, Edge::Left);

        d.input(&l, pad(-28, 18));
        d.input(&l, a());
        d.input(&l, pad(8, -18));
        apply(&mut d, &mut l);
        assert_eq!(l.rooms[1].door_edge, Edge::Right);
        assert_eq!(l.rooms[1].offset_m, 6.);

        // The nearer gap at y = 11 would only link the two rooms to each other.
        l.rooms[1].offset_m = 2.;
        assert!(matches!(l.plan(), Err(LayoutError::NoPath(_))));
    }

    #[test]
    fn draw_move_and_resize_keep_identity_and_undo_is_requested_once() {
        let (mut d, mut l) = setup();
        first_room(&mut d, &mut l);
        let id = l.rooms[0].room.id;
        d.input(&l, a());
        d.input(&l, a());
        d.input(&l, pad(-1, 0));
        apply(&mut d, &mut l);
        assert_eq!(l.rooms[0].room.floor.min, [-9., 4.]);
        d.input(&l, a());
        d.input(&l, pad(0, 1));
        d.input(&l, a());
        d.input(&l, pad(1, -1));
        d.input(&l, x());
        d.input(&l, pad(-1, 0));
        apply(&mut d, &mut l);
        assert_eq!(l.rooms[0].room.id, id);
        assert_eq!(l.rooms[0].room.floor, Rect::between([-10., 4.], [-4., 9.]));
        assert_eq!(d.input(&l, x()), Action::Undo);
        assert_eq!(d.input(&l, Input::default()), Action::Stay);
    }

    #[test]
    fn property_edits_apply_together_and_delete_requires_confirmation() {
        let (mut d, mut l) = setup();
        first_room(&mut d, &mut l);
        d.input(&l, a());
        d.input(&l, pad(0, 2));
        for i in 0..5 {
            if i > 0 {
                d.input(&l, pad(0, 1));
            }
            d.input(&l, pad(1, 0));
        }
        assert_eq!(l.rooms[0].room.spec.kind, RoomKind::Living);
        apply(&mut d, &mut l);
        assert_eq!(l.rooms[0].room.spec.kind, RoomKind::Dining);
        assert_eq!(l.rooms[0].choice.floor, Some(Material::Marble));
        assert_eq!(l.rooms[0].room.spec.door, RoomDoor::Double);
        assert_eq!(l.rooms[0].door_edge, Edge::Rear);
        assert_eq!(l.rooms[0].offset_m, 0.5);
        for confirm in [false, true] {
            d.input(&l, a());
            d.input(&l, pad(0, -1));
            assert_eq!(d.input(&l, a()), Action::Stay);
            if confirm {
                apply(&mut d, &mut l);
            } else {
                d.input(&l, b());
                assert_eq!(l.rooms.len(), 1);
            }
        }
        assert!(l.rooms.is_empty());
    }

    #[test]
    fn the_row_of_the_furniture_set_names_its_main_piece_and_skips_the_own_one() {
        let (mut d, mut l) = setup();
        first_room(&mut d, &mut l);
        let title = |main: &str| format!("Furniture set  ·  {main}");
        d.input(&l, a());
        d.input(&l, pad(0, 8));
        assert_eq!((d.set_of(), d.looked_at()), (Some(0), Some(0)));
        let mut read = |l: &Layout, right| {
            d.input(l, pad(right, 0));
            let (title, note, _, valid) = d.hint(l, false);
            assert!(valid && note.chars().count() <= 48, "{note}");
            assert!(title.chars().count() <= 48, "{title}");
            (title, note)
        };
        // A room of 4 x 4 m takes the small sets.
        let own = title("White sofa, brown cushions");
        let auto = (own, "From the style, warm modern.".to_owned());
        assert_eq!(read(&l, 0), auto);
        for (main, set) in [
            ("Light grey sofa, steel feet", "Light marble"),
            ("Black leather sofa", "Dark club"),
            ("Rounded light grey sofa", "Classic"),
        ] {
            let note = format!("{set} set. Walls and lamps stay.");
            assert_eq!(read(&l, 1), (title(main), note));
        }
        assert_eq!(read(&l, 1), auto);
        assert_eq!(read(&l, -1).0, title("Rounded light grey sofa"));
        // Where the walls are the ones of that set, it is the automatic one.
        l.choice.style = Some(Style::Classic);
        read(&l, 1);
        assert_eq!(read(&l, 0).1, "From the style, classic.");
        assert_eq!(read(&l, -1).0, title("Black leather sofa"));
        assert_eq!(read(&l, -1).0, title("Light grey sofa, steel feet"));
        // The size of the room decides which one is named.
        l.rooms[0].room.floor = Rect::between([-9., 4.], [-3., 10.]);
        d.input(&l, b());
        d.input(&l, a());
        d.input(&l, pad(0, 8));
        d.input(&l, pad(1, 0));
        d.input(&l, pad(1, 0));
        assert_eq!(d.hint(&l, false).0, title("Cream sofa, gold edge"));
        // A type without sets forgets the choice when it is applied.
        l.choice.style = None;
        l.rooms[0].choice.collection = Some(Collection(Style::DarkClub));
        d.input(&l, b());
        for (kind, kept) in [(RoomKind::Dining, true), (RoomKind::Kitchen, false)] {
            d.input(&l, a());
            d.input(&l, pad(0, 2));
            d.input(&l, pad(1, 0));
            apply(&mut d, &mut l);
            assert_eq!(l.rooms[0].room.spec.kind, kind);
            assert_eq!(l.rooms[0].choice.collection.is_some(), kept);
        }
    }

    /// Thousands of rooms drawn, moved and with their doors shifted. The
    /// walls of every floor which the board takes can be built.
    #[test]
    fn the_board_takes_no_door_which_the_walls_would_block() {
        let mut state = 7u64;
        let mut roll = |n: u64| {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            ((state >> 33) % n) as f32
        };
        let (mut taken, mut refused, mut others) = (0, 0, 0);
        for _ in 0..60 {
            let mut l = setup().1;
            for _ in 0..60 {
                let r = l.house;
                let [w, d] = [r.max[0] - r.min[0], r.max[1] - r.min[1]];
                let low = [r.min[0] + roll(w as u64), r.min[1] + roll(d as u64)];
                let high = [low[0] + 3. + roll(5), low[1] + 3. + roll(5)];
                let change = match l.rooms.len() {
                    n if n > 0 && roll(3) > 0. => {
                        let i = roll(n as u64) as usize;
                        let mut p = l.rooms[i];
                        let tool = [Tool::Offset, Tool::Wall, Tool::Opening][roll(3) as usize];
                        adjust(&mut p, tool, 1 + roll(3) as i32);
                        if tool != Tool::Offset {
                            refit_door(&l, Some(i), &mut p);
                        }
                        Change::Place(i, p)
                    }
                    _ => Change::Draw(Rect::between(low, high), RoomKind::Bedroom, None),
                };
                match change.proposal(&l) {
                    Ok((next, plan)) => {
                        assert_eq!(walls::panels(&plan).err(), None);
                        taken += 1;
                        l = next;
                    }
                    Err(_) if change.checked(&l, Layout::plan).is_ok() => refused += 1,
                    Err(_) => others += 1,
                }
            }
        }
        println!("{taken} taken, {refused} refused for the walls alone, {others} for the plan");
        assert!(taken > 600 && refused > 0);
    }

    #[test]
    fn only_a_room_with_several_sets_has_that_row() {
        for &kind in KINDS {
            use RoomKind::*;
            let several = matches!(kind, Living | Dining | Bedroom | Study);
            let all = tools(kind);
            assert_eq!(all.contains(&Tool::Collection), several, "{kind:?}");
            assert_eq!(all.len(), TOOLS.len() - usize::from(!several));
            let floor = Rect::between([-9., 4.], [-3., 10.]);
            let mut p = new_room(&setup().1, floor, kind);
            p.choice.furniture = Furniture::Full;
            adjust(&mut p, Tool::Collection, 1);
            assert_eq!(p.choice.collection.is_some(), several, "{kind:?}");
            let mut bare = p;
            bare.choice.furniture = Furniture::None;
            adjust(&mut bare, Tool::Collection, 1);
            assert_eq!(bare.choice.collection, p.choice.collection);
        }
    }

    #[test]
    fn style_furniture_and_feature_wall_change_the_look_and_never_the_walls() {
        let (mut d, mut l) = setup();
        first_room(&mut d, &mut l);
        let plan = l.plan().unwrap();
        // Steps down from Move, the values in turn, and how many there are.
        let read = |l: &Layout| {
            let c = l.rooms[0].choice;
            [
                style_label(c.style).to_owned(),
                furniture_label(c.furniture).to_owned(),
                feature_label(c.feature),
            ]
        };
        for (which, (at, name, values)) in [
            (
                7,
                "Style",
                &[
                    "Warm modern",
                    "Light marble",
                    "Dark club",
                    "Classic",
                    "Auto",
                ][..],
            ),
            (9, "Furniture", &["Small", "Full", "None", "Auto"]),
            (
                10,
                "Feature wall",
                &["Front", "Right", "Rear", "Left", "Off", "Auto"],
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let mut notes = Vec::new();
            for (n, value) in values.iter().enumerate() {
                d.input(&l, a());
                d.input(&l, pad(0, at));
                assert_eq!(
                    d.hint(&l, false).0,
                    format!("{name}  ·  {}", {
                        let before = if n == 0 { "Auto" } else { values[n - 1] };
                        before
                    })
                );
                // Two steps on and one back is one step on.
                for step in [2, -1] {
                    for _ in 0..i32::abs(step) {
                        d.input(&l, pad(step.signum(), 0));
                    }
                }
                let (title, note, prompts, valid) = d.hint(&l, false);
                assert_eq!(title, format!("{name}  ·  {value}"));
                assert!(valid && prompts.contains(&("D-Pad L/R", "← →", "Change")));
                assert!(note.chars().count() <= 60, "{note}");
                notes.push(note);
                let before = l.clone();
                apply(&mut d, &mut l);
                assert_ne!(l, before);
                assert_eq!(read(&l)[which], *value);
                assert_eq!(l.plan().unwrap(), plan);
                assert_eq!(d.input(&l, x()), Action::Undo);
            }
            notes.dedup();
            assert!(notes.len() > 2, "{notes:?}");
        }
        assert_eq!(l.rooms[0].choice, RoomChoice::default());
    }

    #[test]
    fn a_room_takes_its_choices_along_when_it_is_moved_copied_or_renamed() {
        let (mut d, mut l) = setup();
        first_room(&mut d, &mut l);
        let choice = RoomChoice {
            style: Some(Style::DarkClub),
            furniture: Furniture::Small,
            feature: Feature::On(Edge::Rear),
            floor: Some(Material::Marble),
            collection: Some(Collection(Style::Classic)),
            ..RoomChoice::default()
        };
        l.rooms[0].choice = choice;
        // Move one metre to the right.
        d.input(&l, a());
        d.input(&l, a());
        d.input(&l, pad(1, 0));
        apply(&mut d, &mut l);
        // Another type of room.
        d.input(&l, a());
        d.input(&l, pad(0, 2));
        d.input(&l, pad(1, 0));
        apply(&mut d, &mut l);
        assert_eq!(l.rooms[0].choice, choice);
        // A copy, and then the original is removed.
        d.input(&l, a());
        d.input(
            &l,
            Input {
                catalog: true,
                ..Input::default()
            },
        );
        apply(&mut d, &mut l);
        assert_eq!(l.rooms.len(), 2);
        let next = Change::Delete(0).checked(&l, Layout::plan).unwrap().0;
        assert_eq!(next.rooms.len(), 1);
        assert_eq!(next.rooms[0].choice, choice);
        // A new room starts without any.
        assert_eq!(preset(&l, [0., 8.], 3).choice, RoomChoice::default());
    }

    #[test]
    fn the_windows_of_every_outside_wall_change_from_the_board() {
        let (mut d, mut l) = setup();
        let grid = Input {
            grid: true,
            ..Input::default()
        };
        assert!(
            d.hint(&l, false)
                .2
                .contains(&("LS Click", "Ctrl", "Windows"))
        );
        // Six metres from the left wall and four from the street.
        assert_eq!(d.input(&l, grid), Action::Stay);
        assert_eq!(d.wall(), Some(0));
        assert_eq!(d.selected(&l), None);
        assert!(d.model_edit(&l).is_none() && d.provisional().is_none());
        let plan = l.plan().unwrap();
        let mut seen = Vec::new();
        for (wall, name) in [(0, "Street"), (2, "Left"), (1, "Garden"), (3, "Right")] {
            assert_eq!(d.wall(), Some(wall));
            for amount in ["None", "Some", "Most", "Auto", "None"] {
                let Action::Apply(next) = d.input(&l, pad(1, 0)) else {
                    panic!("windows");
                };
                assert_eq!(next.plan().unwrap(), plan);
                let changed: Vec<_> = (0..4)
                    .filter(|&i| next.windows[i] != l.windows[i])
                    .collect();
                assert_eq!(changed, [wall]);
                l = next;
                let (title, note, prompts, valid) = d.hint(&l, true);
                assert_eq!(title, format!("{name} wall  ·  Windows: {amount}"));
                assert!(valid && note.ends_with('.'));
                assert_eq!(prompts.len(), 5);
            }
            seen.push(wall);
            assert_eq!(d.input(&l, pad(0, 1)), Action::Stay);
        }
        assert_eq!(d.wall(), Some(0));
        assert_eq!(l.windows, [Windows::None; 4]);
        let Action::Apply(back) = d.input(&l, pad(-1, 0)) else {
            panic!("windows");
        };
        assert_eq!(back.windows[0], Windows::Auto);
        // Undo and redo leave the player at the same wall.
        assert_eq!(d.input(&l, x()), Action::Undo);
        assert_eq!(
            d.input(
                &l,
                Input {
                    reset: true,
                    ..Input::default()
                }
            ),
            Action::Redo
        );
        assert_eq!(d.input(&l, a()), Action::Stay);
        assert_eq!(d.input(&l, grid), Action::Stay);
        assert_eq!(d.wall(), Some(0));
        // Back leads to the plan first, then to the desk.
        assert_eq!(d.input(&l, b()), Action::Stay);
        assert_eq!(d.wall(), None);
        assert_eq!(d.input(&l, b()), Action::Exit);
        // While a room is drawn the same button does nothing.
        let mut d = Drawing::new(&l);
        d.input(&l, a());
        d.input(&l, pad(3, -3));
        let before = d.preview();
        assert_eq!(d.input(&l, grid), Action::Stay);
        assert_eq!((d.wall(), d.preview()), (None, before));
    }

    /// The buttons which OfficeChoices.ps1 presses on the upper floor of the
    /// drawing named control. Another path through the menus breaks it.
    #[test]
    fn the_scripted_check_reaches_every_choice() {
        let mut l = Layout::blank(28, 18, Design::default().garage);
        l.upstairs = true;
        let mut tank = preset(
            &Layout::blank(28, 18, Design::default().garage),
            [0., 8.],
            0,
        );
        tank.room.spec.kind = RoomKind::Aquarium;
        tank.room.floor = Rect::between([-14., 12.], [-6., 18.]);
        tank.door_edge = Edge::Right;
        l.rooms.push(tank);
        l.plan().unwrap();
        let mut d = Drawing::new(&l);
        let press = |d: &mut Drawing, l: &mut Layout, keys: &[Input]| {
            for &key in keys {
                if let Action::Apply(next) = d.input(l, key) {
                    *l = next;
                }
                d.input(l, Input::default());
            }
        };
        let grid = Input {
            grid: true,
            ..Input::default()
        };
        let up = Input {
            movement: [0., 1.],
            ..Input::default()
        };
        press(&mut d, &mut l, &[grid, pad(-1, 0), b(), up, up]);
        press(&mut d, &mut l, &[pad(0, -1), pad(0, -1)]);
        assert_eq!(l.windows[0], Windows::Most);
        assert_eq!(d.selected(&l), Some(0));
        let mut seen = vec![l.rooms[0].choice];
        for ups in 2..=4 {
            let mut keys = vec![a()];
            keys.extend(vec![pad(0, -1); ups]);
            keys.extend([pad(1, 0), a()]);
            press(&mut d, &mut l, &keys);
            assert_eq!(d.selected(&l), Some(0));
            seen.push(l.rooms[0].choice);
        }
        assert_ne!(seen[1].feature, seen[0].feature);
        assert_ne!(seen[2].furniture, seen[1].furniture);
        assert_ne!(seen[3].style, seen[2].style);
        assert_eq!(l.rooms.len(), 1);
        assert_eq!(d.input(&l, x()), Action::Undo);
    }

    #[test]
    fn the_floor_tool_says_what_the_room_gets_and_a_choice_beats_the_style() {
        let (mut d, mut l) = setup();
        first_room(&mut d, &mut l);
        let hint = |l: &Layout, by| {
            let mut d = d.clone();
            d.input(l, a());
            d.input(l, pad(0, 3));
            d.input(l, pad(by, 0));
            let (label, detail, ..) = d.hint(l, false);
            (label, detail)
        };
        let auto = |text: &str| ("Floor  ·  From the style".to_owned(), text.to_owned());
        let marble = auto("The style gives this room a marble floor.");
        let stone = auto("The style gives this room a stone floor.");
        assert_eq!(hint(&l, 0), marble);
        // The first drawings have stone in these rooms, and keep it.
        l.rooms[0].room.spec.finish = Finish::Limestone;
        assert_eq!(hint(&l, 0), stone);
        l.choice.style = Some(Style::Classic);
        assert_eq!(hint(&l, 0), marble);
        l.rooms[0].choice.style = Some(Style::DarkClub);
        assert_eq!(hint(&l, 0), stone);
        let stays = "This floor stays when the style changes.";
        for (by, name) in [(1, "Marble"), (2, "Stone"), (-1, "Stone")] {
            let (label, detail) = hint(&l, by);
            assert_eq!(label, format!("Floor  ·  {name}"));
            assert_eq!(detail, stays);
        }
        l.rooms[0].choice.style = None;
        l.choice.floor = Some(Material::Stone);
        let hall = ("Floor  ·  As in the hall", "The hall has a stone floor.");
        assert_eq!(hint(&l, 0), (hall.0.into(), hall.1.into()));
        l.choice.floor = None;
        l.choice.style = Some(Style::LightMarble);
        d.input(&l, a());
        d.input(&l, pad(0, 7));
        assert_eq!(d.hint(&l, false).1, "Same as the house: Light marble.");
    }

    #[test]
    fn front_entrance_conflict_updates_before_apply_and_clears_on_cancel() {
        let (mut d, l) = setup();
        let first = d.cursor();
        d.input(&l, a());
        assert!(d.hint(&l, false).3);
        d.input(&l, pad(8, 4));
        for x in [0., -1.] {
            assert_eq!(d.cursor(), [x, 0.]);
            let (_, detail, _, valid) = d.hint(&l, false);
            assert!(!valid && detail.contains("front entrance"));
            d.input(&l, pad(-1, 0));
        }
        assert_eq!(d.cursor(), [-2., 0.]);
        assert!(d.hint(&l, false).3);
        assert!(l.rooms.is_empty());
        d.input(&l, pad(1, 0));
        assert!(!d.hint(&l, false).3);
        assert_eq!(d.input(&l, b()), Action::Stay);
        assert_eq!(d.cursor(), first);
        assert!(d.hint(&l, false).3);
        assert_eq!(d.input(&l, x()), Action::Undo);
    }

    #[test]
    fn room_door_on_an_exterior_wall_is_blocked_during_edits() {
        let (mut d, mut l) = setup();
        first_room(&mut d, &mut l);
        l.rooms[0].room.floor.min[0] = l.house.min[0];
        assert!(l.plan().is_ok());
        d.input(&l, a());
        d.input(&l, pad(2, 4)); // Right to left, on the facade.
        assert!(!d.hint(&l, false).3);
        d.input(&l, pad(0, 1)); // Choosing another tool keeps the conflict visible.
        assert!(!d.hint(&l, false).3);
        d.input(&l, pad(1, -1)); // Front wall faces open floor.
        assert!(d.hint(&l, false).3);
        assert_eq!(l.rooms[0].door_edge, Edge::Right);
        d.input(&l, b());
        assert_eq!(d.provisional(), None);
    }

    #[test]
    fn shared_wall_is_a_valid_start_and_failed_changes_preserve_the_preview() {
        let (mut d, mut l) = setup();
        first_room(&mut d, &mut l);
        d.input(&l, pad(-2, -2));
        assert_eq!(d.selected(&l), None);
        d.input(&l, a());
        d.input(&l, pad(4, 4));
        let (_, detail, _, valid) = d.hint(&l, false);
        assert!(!valid && detail.contains("floors separate"));
        assert_eq!(d.input(&l, a()), Action::Stay);
        assert!(!d.hint(&l, false).3);
        assert_eq!(l.rooms.len(), 1);
        d.input(&l, pad(0, -8));
        assert!(d.hint(&l, false).3);
        let ghost = d.preview();
        assert!(matches!(d.input(&l, a()), Action::Apply(_)));
        d.rejected("Model limit");
        assert_eq!(d.preview(), ghost);
        assert_eq!(d.hint(&l, false).1, "Model limit");
        apply(&mut d, &mut l);
        assert_ne!(l.rooms[0].room.id, l.rooms[1].room.id);
    }
}
