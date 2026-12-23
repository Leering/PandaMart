//! Each starting point retains its edited geometry, even after switching plans.
pub(super) use super::super::mansionplan::edit::LANDING;
use super::super::mansionplan::{
    Attachment, Design, Entrance, FrontDoor, Plan, PlanError, Rect, Roof, RoomKind, Side,
    edit::{Layout, LayoutError, Style},
    reef::Unfit,
};
use super::super::mansiontrial::{BAYS, Bar, Ground, Missing, Shown, Space, Storey, refusal};
use super::Blocked;
use super::draw::{
    Drawing, GARDENS, GROUNDS, KINDS, MOODS, floor_label, garden_words, house_label, mood_label,
    room_label, rule, set_title, style_note,
};
use crate::shopmoney::money;
use larp_hle::settings::shop::furniture::{
    self as ui, Input, Prompt,
    architect_overlay::{self, Floorplan, Stair},
};

/// Floors which a saved drawing may have, up to the last default quote under
/// the account cap. The builder allows far fewer. See `Draft::next_floor`.
pub(super) const MAX_FLOORS: usize = 19;

/// The most floors of a home on sale. A house of five has stood in the game and
/// carried the player (HomeScout 20261223-094531-375). Nobody has seen a higher
/// one there, so none is drawn or sold until somebody has. Raise it then, with
/// the words of `NOT_SOLD`. Drawings and choices keep `MAX_FLOORS`, for the saved
/// ones of before.
pub(in super::super) const SOLD_FLOORS: usize = 5;
pub(in super::super) const NOT_SOLD: &str = "Homes with more than 5 floors are not sold yet.";

/// Why there is no further floor.
const HIGHEST: &str = "The game cannot hold another floor of this size.";
const PARKED: &str = "The game cannot hold another floor of this size.\nIt can without the garage.";
pub(super) const NO_STAIRS: &str = "There is no space for stairs to another floor.";
const BUDGET: &str = "No further floors fit the construction budget.";
const BUILDING: &str = "Building model…";

/// Why no garage is offered at the player's home, or at any plot.
pub(super) const NO_GARAGE: &str = "There is no space on the plot for a garage.";

/// Once for a drawing of an earlier version.
const FLAT_ROOF: &str = "Pitched roofs are not built yet. This house gets a flat one.";

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Levels {
    pub(super) active: usize,
    // Ground to roof, excluding the layout currently on the table.
    pub(super) inactive: Vec<Layout>,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Draft {
    pub current: Layout,
    pub(super) index: usize,
    pub(super) other: [Option<Layout>; 3],
    pub(super) levels: [Levels; 3],
}

impl Default for Draft {
    fn default() -> Self {
        Self {
            current: Layout::blank(28, 18, Design::default().garage),
            index: 0,
            other: [None, None, None],
            levels: Default::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Field {
    Layout,
    Floor,
    RemoveFloor,
    Garage,
    Bays,
    Side,
    Door,
    Style,
    HallFloor,
    Light,
    Garden,
    Width,
    Depth,
    FrontPosition,
    GardenPosition,
    GaragePosition,
    View,
    Room(usize),
    Opening(usize),
    /// Side of the first flight, in a house of more than one floor.
    Stair,
}

/// Warm modern is the one a house has without a choice, so it is not saved.
const STYLES: &[Option<Style>] = &[
    None,
    Some(Style::LightMarble),
    Some(Style::DarkClub),
    Some(Style::Classic),
];

pub(super) const FIELDS: &[Field] = &[
    Field::Layout,
    // Above the rows which go away with the garage, so it keeps its place.
    Field::Bays,
    Field::Garage,
    Field::Side,
    Field::Door,
    Field::Style,
    Field::HallFloor,
    Field::Light,
    Field::Garden,
    Field::Width,
    Field::Depth,
    Field::FrontPosition,
    Field::GardenPosition,
    Field::GaragePosition,
    Field::View,
];

impl Field {
    pub(super) fn room_index(self) -> Option<usize> {
        match self {
            Self::Room(i) | Self::Opening(i) => Some(i),
            _ => None,
        }
    }
}

fn cycle<T: Copy + PartialEq>(list: &[T], current: T, delta: i32) -> T {
    let i = list.iter().position(|v| *v == current).unwrap_or(0) as i64;
    list[(i + i64::from(delta)).rem_euclid(list.len() as i64) as usize]
}

// Extra construction only. No money is taken by drawing or undoing a level.
// Round up to whole dollars at every step, including with a custom $1 base.
pub(super) fn quote(count: usize, base: u32) -> (i64, Option<i64>) {
    let mut price = i64::from(base.max(1));
    let mut total = 0;
    for _ in 1..count.min(MAX_FLOORS) {
        total += price;
        price += (price + 1) / 2;
    }
    let next = (count < MAX_FLOORS && total + price <= 1_000_000_000).then_some(price);
    (total, next)
}

/// A wall stands in front of a door of the house.
fn blocked(e: &LayoutError) -> bool {
    matches!(
        e,
        LayoutError::DoorSpace(_) | LayoutError::Structure(PlanError::BlockedDoor(_))
    )
}

impl Draft {
    pub(super) fn level(&self) -> usize {
        self.levels[self.index].active
    }
    pub(super) fn floors(&self) -> usize {
        self.levels[self.index].inactive.len() + 1
    }
    pub(super) fn layouts(&self) -> impl Iterator<Item = &Layout> {
        let stack = &self.levels[self.index];
        let (below, above) = stack.inactive.split_at(stack.active);
        below.iter().chain([&self.current]).chain(above)
    }
    pub(super) fn estimate(&self) -> (i64, Option<i64>) {
        quote(
            self.floors(),
            crate::shopconfig::money(crate::shopconfig::K::MANSION_FLOOR),
        )
    }
    /// The price of one more floor, or why there is none. `house` is this
    /// drawing after the builder has been over it.
    pub(super) fn next_floor(&self, house: Option<&Shown>) -> Result<i64, &'static str> {
        if self.floors() >= SOLD_FLOORS {
            return Err(NOT_SOLD);
        }
        let price = self.estimate().1.ok_or(BUDGET)?;
        let space = house.map(|h| h.space);
        match space.map(|s| s.floor) {
            Some(Ok(_)) => Ok(price),
            Some(Err(Bar::Objects)) if space.is_some_and(|s| s.raises) => Err(PARKED),
            Some(Err(Bar::Objects)) => Err(HIGHEST),
            Some(Err(Bar::Stairs)) => Err(NO_STAIRS),
            None => Err(BUILDING),
        }
    }
    fn floor_space(&self, house: Option<&Shown>) -> Option<String> {
        let next = self.floors() + 1;
        space(house, |s| {
            Some(format!("Floor {next} takes {}.", s.floor.ok()?))
        })
    }
    pub(super) fn validate_levels(&self) -> Result<(), LayoutError> {
        for (i, stack) in self.levels.iter().enumerate() {
            let active = if i == self.index {
                Some(&self.current)
            } else {
                self.other[i].as_ref()
            };
            let Some(active) = active else {
                if !stack.inactive.is_empty() || stack.active != 0 {
                    return Err(LayoutError::HouseSize);
                }
                continue;
            };
            if stack.active > stack.inactive.len() || stack.inactive.len() >= MAX_FLOORS {
                return Err(LayoutError::HouseSize);
            }
            let (below, above) = stack.inactive.split_at(stack.active);
            for (level, layout) in below.iter().chain([active]).chain(above).enumerate() {
                if layout.upstairs != (level > 0)
                    || layout.house != active.house
                    || layout.front != active.front
                    || layout.front_x != active.front_x
                    || layout.garden_x != active.garden_x
                    || layout.garage != active.garage
                    || layout.garage_y != active.garage_y
                    || layout.roof != active.roof
                    || layout.choice != active.choice
                {
                    return Err(LayoutError::HouseSize);
                }
                if !stack.inactive.is_empty() {
                    layout.check_landing()?;
                }
                layout.plan()?;
            }
        }
        Ok(())
    }

    pub(super) fn add_floor(&mut self) -> Result<(), &'static str> {
        if self.estimate().1.is_none() {
            return Err(BUDGET);
        }
        self.current.check_landing().map_err(reason)?;
        let mut blank = self.current.clone();
        blank.rooms.clear();
        blank.windows = Default::default();
        blank.upstairs = true;
        let stack = &mut self.levels[self.index];
        stack
            .inactive
            .insert(stack.active, std::mem::replace(&mut self.current, blank));
        stack.active = stack.inactive.len();
        Ok(())
    }

    pub(super) fn remove_top(&mut self) {
        let stack = &mut self.levels[self.index];
        if stack.active > 0 && stack.active == stack.inactive.len() {
            self.current = stack.inactive.pop().unwrap();
            stack.active -= 1;
        }
    }

    fn switch_floor(&mut self, delta: i32) {
        let target =
            (self.level() as i64 + i64::from(delta)).rem_euclid(self.floors() as i64) as usize;
        let stack = &mut self.levels[self.index];
        if target == stack.active {
            return;
        }
        let next = stack.inactive.remove(if target < stack.active {
            target
        } else {
            target - 1
        });
        let insert = stack.active - usize::from(target < stack.active);
        stack
            .inactive
            .insert(insert, std::mem::replace(&mut self.current, next));
        stack.active = target;
    }

    pub fn rooms(&self) -> usize {
        self.current.rooms.len()
    }
    fn count(&self) -> usize {
        self.floor_row() + 1
    }
    /// The rows of the house. Without a garage there is none to place.
    fn fields(&self) -> impl Iterator<Item = Field> {
        let parked = self.current.garage.bays > 0;
        let of_garage = |f| matches!(f, Field::Garage | Field::Side | Field::GaragePosition);
        let all = FIELDS.iter().copied();
        all.filter(move |&f| parked || !of_garage(f))
    }
    pub(super) fn floor_row(&self) -> usize {
        self.fields().count() + 2 * self.rooms() + if self.floors() > 1 { 2 } else { 0 }
    }
    /// Where a row is now. An undo can bring others back above it.
    pub(super) fn row(&self, f: Field) -> Option<usize> {
        (0..self.count()).find(|&i| self.field(i) == f)
    }
    pub(super) fn field(&self, cursor: usize) -> Field {
        if let Some(f) = self.fields().nth(cursor) {
            return f;
        }
        let i = cursor - self.fields().count();
        if cursor == self.floor_row() {
            Field::Floor
        } else if i == 2 * self.rooms() {
            Field::Stair
        } else if i == 2 * self.rooms() + 1 {
            Field::RemoveFloor
        } else if i < self.rooms() {
            Field::Room(i)
        } else {
            Field::Opening(i - self.rooms())
        }
    }

    pub fn change(&mut self, f: Field, delta: i32) -> Result<(), LayoutError> {
        // Another floor or drawing on the table is shown as it is.
        if matches!(f, Field::Floor | Field::Layout) {
            return self.alter(f, delta);
        }
        let old = self.clone();
        let positions = [
            Field::FrontPosition,
            Field::GardenPosition,
            Field::GaragePosition,
        ];
        let mut why = None;
        // A door goes on past a wall which would block it. The widest one is
        // free again after 5 m.
        for by in 1..=if positions.contains(&f) { 5 } else { 1 } {
            let mut next = old.clone();
            let changed = next.alter(f, delta * by);
            let check = |(old, new)| rule(old)(new).map(drop);
            let found = changed.and_then(|_| old.layouts().zip(next.layouts()).try_for_each(check));
            match found {
                Err(e) if blocked(&e) => _ = why.get_or_insert(e),
                Err(_) if why.is_some() => break,
                // The caller checks the rest of the plan.
                _ => {
                    changed?;
                    *self = next;
                    return Ok(());
                }
            }
        }
        why.map_or(Ok(()), Err)
    }

    /// The same without the check of the doors.
    pub(super) fn alter(&mut self, f: Field, delta: i32) -> Result<(), LayoutError> {
        let d = &mut self.current;
        let metres = delta as f32;
        match f {
            Field::Floor => self.switch_floor(delta),
            Field::RemoveFloor => (),
            Field::Layout => {
                let index = cycle(&[0, 1, 2], self.index, delta);
                if index == self.index {
                    return Ok(());
                }
                let next = match self.other[index].take() {
                    // Each visited drawing owns its entire exterior. Moving the
                    // garage or widening the front door in another drawing
                    // could put a doorway through this one's partitions.
                    Some(saved) => saved,
                    None => {
                        let mut starter = if index == 1 {
                            Design::guest_wing()
                        } else {
                            Design::default()
                        };
                        starter.front_door = d.front;
                        starter.roof = Roof::Flat;
                        starter.garage = d.garage;
                        let mut starter = Layout::from_design(&starter)?;
                        starter.choice = d.choice.clone();
                        starter
                    }
                };
                self.other[self.index] = Some(std::mem::replace(d, next));
                self.index = index;
            }
            Field::Garage => {
                d.garage.attachment = cycle(
                    &[Attachment::Attached, Attachment::Detached],
                    d.garage.attachment,
                    delta,
                )
            }
            Field::Bays => *d = d.with_bays(cycle(&[2, 3, 4, 0], d.garage.bays, delta)),
            Field::Side => d.garage.side = cycle(&[Side::Left, Side::Right], d.garage.side, delta),
            Field::Door => {
                d.front = cycle(
                    &[FrontDoor::Pivot, FrontDoor::Double, FrontDoor::Sliding],
                    d.front,
                    delta,
                )
            }
            Field::Style => d.choice.style = cycle(STYLES, d.choice.style, delta),
            Field::Stair => {
                let sides = [None, Some(Side::Left), Some(Side::Right)];
                d.choice.stair = cycle(&sides, d.choice.stair, delta);
            }
            Field::HallFloor => d.choice.floor = cycle(GROUNDS, d.choice.floor, delta),
            Field::Light => d.choice.light = cycle(MOODS, d.choice.light, delta),
            Field::Garden => d.choice.garden = cycle(GARDENS, d.choice.garden, delta),
            Field::Width => {
                d.house.min[0] -= metres;
                d.house.max[0] += metres;
            }
            Field::Depth => d.house.max[1] += metres,
            Field::FrontPosition => d.front_x += metres,
            Field::GardenPosition => d.garden_x += metres,
            Field::GaragePosition => d.garage_y += metres,
            Field::View => {}
            Field::Room(i) | Field::Opening(i) => {
                if let Some(p) = d.rooms.get_mut(i) {
                    if matches!(f, Field::Opening(_)) {
                        super::draw::adjust_opening(p, delta);
                    } else {
                        p.room.spec.kind = cycle(KINDS, p.room.spec.kind, delta);
                        super::draw::forget(p);
                    }
                }
            }
        }
        if !matches!(
            f,
            Field::Floor
                | Field::RemoveFloor
                | Field::Layout
                | Field::View
                | Field::Room(_)
                | Field::Opening(_)
        ) {
            // Change the envelope everywhere or reject the entire edit,
            // including a conflict on a floor hidden from the table.
            for l in &mut self.levels[self.index].inactive {
                l.house = self.current.house;
                l.front = self.current.front;
                l.front_x = self.current.front_x;
                l.garden_x = self.current.garden_x;
                l.garage = self.current.garage;
                l.garage_y = self.current.garage_y;
                l.roof = self.current.roof;
                l.choice = self.current.choice.clone();
                l.check_landing()?;
                l.plan()?;
            }
        }
        Ok(())
    }

    fn removal_note(&self) -> String {
        let rooms = match self.rooms() {
            0 => "Empty".into(),
            1 => "1 room".into(),
            n => format!("{n} rooms"),
        };
        format!(
            "Floor {} · {rooms} · Undo restores this floor.",
            self.floors()
        )
    }

    pub(super) fn describe(
        &self,
        f: Field,
        angle: usize,
        house: Option<&Shown>,
    ) -> (String, String) {
        let d = &self.current;
        let b = d.garage;
        let dims = |r: Rect| format!("{} × {} m", r.max[0] - r.min[0], r.max[1] - r.min[1]);
        match f {
            Field::Floor => {
                let total = self.estimate().0;
                (
                    format!("Floor {} of {}", self.level() + 1, self.floors()),
                    match self.next_floor(house) {
                        Ok(next) => {
                            format!("Next {}  ·  Extra floors {}", money(next), money(total))
                        }
                        Err(why) => {
                            let rooms = house.and_then(|h| h.blocked.clone());
                            let rooms = rooms.filter(|_| why == NO_STAIRS);
                            rooms.unwrap_or_else(|| why.into())
                        }
                    },
                )
            }
            Field::RemoveFloor => (
                "Remove top floor".into(),
                if self.level() + 1 == self.floors() {
                    self.removal_note()
                } else {
                    format!("Switch to floor {} to remove it.", self.floors())
                },
            ),
            Field::Layout => {
                let name = match self.index {
                    0 if self.rooms() == 0 => "Blank floor",
                    0 => "Your design",
                    1 => "Guest wing",
                    _ => "Balanced",
                };
                (
                    name.into(),
                    format!(
                        "{} · {} room{} · Draw or edit any room",
                        dims(d.house),
                        self.rooms(),
                        if self.rooms() == 1 { "" } else { "s" }
                    ),
                )
            }
            Field::Garage => (
                format!("{:?} garage", b.attachment),
                format!("{} bays · {:?} side", b.bays, b.side),
            ),
            Field::Bays => (
                match b.bays {
                    0 => "No garage".into(),
                    n => format!("{n} parking bays"),
                },
                space(house, |s| {
                    Some(match b.bays {
                        0 => format!("{BAYS} bays take {}.", s.garage?),
                        _ => format!("No garage adds {}.", s.garage?),
                    })
                })
                .unwrap_or_else(|| match b.bays {
                    0 if house.is_some_and(|h| h.space.shut) => NO_GARAGE.into(),
                    0 => "Add bays to park at the house.".into(),
                    _ => format!("{:?} garage · {:?} side", b.attachment, b.side),
                }),
            ),
            Field::Side => (
                format!("{:?} garage", b.side),
                "Garage side as seen from the street".into(),
            ),
            Field::Door => (
                format!("{:?} door", d.front),
                "Main entrance · Street side".into(),
            ),
            Field::Style => (
                format!("Style: {}", house_label(d.choice.style)),
                style_note(d.choice.style.unwrap_or_default(), d.choice.floor)
                    .replace("  ·  ", " · "),
            ),
            Field::HallFloor => (
                format!("Hall floor: {}", floor_label(d.choice.floor)),
                "Rooms have it too, unless they have their own.".into(),
            ),
            Field::Light => (
                format!("Light: {}", mood_label(d.choice.light)),
                "For all lamps. Aquariums keep their own.".into(),
            ),
            Field::Stair => (
                match d.choice.stair {
                    None => "Stairs: Auto".into(),
                    Some(side) => format!("Stairs: {side:?}"),
                },
                match d.choice.stair {
                    None => "First stairs beside the garage if they fit there",
                    Some(_) => "Side of the first stairs, seen from the street",
                }
                .into(),
            ),
            Field::Garden => {
                let (name, what) = garden_words(d.choice.garden);
                let why = house.and_then(|h| no_garden(self, h));
                let text = why.map_or_else(|| what.into(), |both| both.join(" "));
                (format!("Garden: {name}"), text)
            }
            Field::Width => (
                "House width".into(),
                format!("{} · Adjust both sides", dims(d.house)),
            ),
            Field::Depth => (
                "House depth".into(),
                format!("{} · Move the garden wall", dims(d.house)),
            ),
            Field::FrontPosition => (
                "Front door position".into(),
                format!("{} m from left corner", d.front_x - d.house.min[0]),
            ),
            Field::GardenPosition => (
                "Garden door position".into(),
                format!("{} m from left corner", d.garden_x - d.house.min[0]),
            ),
            Field::GaragePosition => (
                "Garage position".into(),
                format!("Side door · {} m from front", d.garage_y),
            ),
            Field::View => (
                "Camera".into(),
                ["Perspective", "Overhead", "Side", "Street"][angle].into(),
            ),
            Field::Room(i) | Field::Opening(i) => {
                let room = &d.rooms[i].room;
                (
                    if matches!(f, Field::Room(_)) {
                        room_label(room.spec.kind).into()
                    } else {
                        format!("{:?} entrance", room.spec.door)
                    },
                    format!(
                        "Room {} · {} · {}",
                        i + 1,
                        room_label(room.spec.kind),
                        dims(room.floor)
                    ),
                )
            }
        }
    }
}

/// Why the chosen garden is not built, and what helps. The builder puts it in
/// before anything the player did not ask for.
fn no_garden(draft: &Draft, house: &Shown) -> Option<[String; 2]> {
    let full = house.missing.iter().find_map(|m| match m {
        Missing::Garden { full } => Some(*full),
        _ => None,
    })?;
    let d = &draft.current;
    let name = garden_words(d.choice.garden).0.to_lowercase();
    let helps = match (full, d.garage.bays) {
        (false, _) => "Make the house wider or move the garden door.",
        (true, 0) => "Choose fewer rooms or floors.",
        (true, _) => "Remove the garage or choose fewer rooms.",
    };
    Some([format!("No room for the {name}."), helps.into()])
}

/// How many pieces of furniture the house can still take in all, and what one
/// change does to that.
fn space(house: Option<&Shown>, change: impl Fn(Space) -> Option<String>) -> Option<String> {
    let house = house.filter(|h| h.refused.is_none())?;
    let left = house.space.left;
    let change = change(house.space)?;
    Some(format!("Furniture space: {left} pieces. {change}"))
}

pub(super) fn reason(e: LayoutError) -> &'static str {
    use LayoutError::*;
    match e {
        Landing => "Keep the front hall clear for the stairs.",
        HouseSize => "Keep both sides of the house at least 6 m.",
        RoomLimit => "Sixteen rooms is the limit.",
        Outside(_) => "Move the room inside the outside walls.",
        Overlap(_, _) => "Rooms may share walls but cannot overlap.",
        DoorSpace(Entrance::HouseSide | Entrance::GarageSide | Entrance::Vehicle(_)) => {
            "Leave room for the garage entrance."
        }
        DoorSpace(_) => "Leave space for the door and its frame.",
        NoPath(_) | UnreachableFloor => "Leave a clear route to every room.",
        RoomSize(_) => "Each room must be at least 3 × 3 m.",
        _ => "Check the walls and doors for conflicts.",
    }
}

/// The dashed guide for a verified move or for a room in the way of the
/// stairs. The flights themselves come from the house, see `show_contents`.
fn show_guide(overlay: &mut Floorplan, view: super::FlightView, draw: &Drawing) {
    overlay.landing = draw
        .stair_outline(overlay.level, view)
        .filter(|_| !overlay.invalid && overlay.active.is_some())
        .map(|r| [r.min[0], r.min[1], r.max[0], r.max[1]]);
}

/// The kind of a room, or its number on the board where another room has the
/// same one or the line would get too long.
fn named(draft: &Draft, level: usize, i: usize, around: usize) -> Option<String> {
    let rooms = &draft.layouts().nth(level)?.rooms;
    let kind = rooms.get(i)?.room.spec.kind;
    let alone = rooms.iter().filter(|p| p.room.spec.kind == kind).count() == 1;
    let floor = match draft.floors() {
        1 => String::new(),
        _ => format!("Floor {} ", level + 1),
    };
    let long = floor + room_label(kind);
    if alone && long.chars().count() + around <= LINE {
        return Some(long);
    }
    Some(match draft.floors() {
        1 => format!("Room {}", i + 1),
        _ => format!("Floor {} room {}", level + 1, i + 1),
    })
}

/// Which room keeps its part of an outside wall closed although the player
/// wants the most glass there. `wall` is its place in `Layout::windows`.
fn wall_note(draft: &Draft, house: &Shown, wall: usize) -> Option<(String, bool)> {
    let here = |c: &&(usize, usize, usize)| (c.0, c.2) == (draft.level(), wall);
    let mut rooms = house.closed.iter().filter(here).map(|c| (c.0, c.1));
    let (level, i) = rooms.next()?;
    let text = match rooms.count() {
        0 => {
            let rooms = &draft.layouts().nth(level)?.rooms;
            let why = match rooms.get(i)?.room.spec.kind {
                RoomKind::Aquarium => " needs this wall for its tank.",
                _ => " keeps this wall closed.",
            };
            named(draft, level, i, why.len())? + why
        }
        n => format!("{} rooms keep their part of it closed.", n + 1),
    };
    Some((text, true))
}

/// What the builder leaves out, in one short line. `room` is the one the
/// player looks at, which comes first. The flag is false if no house can be
/// built at all.
fn note(draft: &Draft, house: &Shown, room: Option<usize>) -> Option<(String, bool)> {
    let floors = draft.floors();
    if let Some(r) = &house.refused {
        return Some((r.sentence(floors), false));
    }
    if floors > SOLD_FLOORS {
        return Some((format!("{NOT_SOLD} Remove the top floor."), false));
    }
    let name = |level: usize, i: usize, around: usize| named(draft, level, i, around);
    let here = |m: &&Missing| match **m {
        Missing::Room(l, i)
        | Missing::Space(l, i)
        | Missing::Upgrade(l, i)
        | Missing::Floor(l, i)
        | Missing::Wide(l, i)
        | Missing::Tight(l, i)
        | Missing::Wall(l, i)
        | Missing::Lamp(l, i)
        | Missing::Tank {
            level: l, room: i, ..
        } => l == draft.level() && Some(i) == room,
        Missing::Hall | Missing::Garage | Missing::Entrance { .. } | Missing::Garden { .. } => {
            false
        }
    };
    let own = house.missing.iter().find(here);
    // Whoever looks at an aquarium reads which tank it gets.
    let level = draft.level();
    let tank = room.filter(|&i| own.is_none() && house.tanks.contains(&(level, i)));
    if let Some(i) = tank {
        const TANK: &str = " has a tank along its wall.";
        return Some((name(level, i, TANK.len())? + TANK, true));
    }
    // One line for all rooms which stay empty, before the player confirms.
    let bare: Vec<_> = house.missing.iter().filter(|m| m.whole_room()).collect();
    if let (None, Some(first)) = (own, bare.first()) {
        let garage = house.space.garage.filter(|_| house.space.furnishes);
        let (full, more) = match garage {
            Some(n) => ("", format!(" No garage adds {n} pieces.")),
            None => ("House is full. ", String::new()),
        };
        let line = |who: &str, stay: &str| format!("{full}{who} {stay} empty.{more}");
        let (long, short) = match **first {
            Missing::Room(l, i) => (name(l, i, line("", "stays").chars().count())?, "1 room"),
            _ => ("The entrance hall".into(), "The hall"),
        };
        let one = line(&long, "stays");
        let text = match bare.len() {
            1 if one.chars().count() <= LINE => one,
            1 => line(short, "stays"),
            n => line(&format!("{n} rooms"), "stay"),
        };
        return Some((text, true));
    }
    let first = own.or(house.missing.first())?;
    let (before, (l, i), after) = match *first {
        Missing::Room(l, i) => ("House is full. ", (l, i), " stays empty."),
        Missing::Space(l, i) => ("", (l, i), " stays empty. Make it larger."),
        Missing::Upgrade(l, i) => ("House is full. ", (l, i), " has a small set."),
        Missing::Floor(l, i) => ("House is full. ", (l, i), " has the hall floor."),
        Missing::Wide(l, i) => ("", (l, i), " is too large for its floor."),
        Missing::Tight(l, i) => ("", (l, i), " has no space for the full set."),
        Missing::Wall(l, i) => ("", (l, i), " has no space at that wall."),
        Missing::Lamp(l, i) => ("House is full. ", (l, i), " has no lamp."),
        Missing::Tank { level, room, why } => match why {
            None => ("House is full. ", (level, room), " has a table tank."),
            Some(Unfit::Small) => ("", (level, room), " has a table tank. Make it larger."),
            Some(Unfit::Wide) => ("", (level, room), " is too wide for a wall tank."),
            Some(Unfit::Door) => ("", (level, room), " has a table tank. Move its doors."),
        },
        Missing::Hall => return Some(("House is full. The hall has less furniture.".into(), true)),
        Missing::Garage => {
            let text = "The plot has no road. The garage is left out.";
            return Some((text.into(), true));
        }
        Missing::Entrance { .. } => {
            let text = "The entrance hall stays empty. Make it larger.";
            return Some((text.into(), true));
        }
        Missing::Garden { .. } => return no_garden(draft, house).map(|[why, _]| (why, true)),
    };
    let name = name(l, i, before.len() + after.len())?;
    Some((format!("{before}{name}{after}"), true))
}

/// For a high house which needs more pieces than the table has.
fn partial_model(floors: usize) -> (String, bool) {
    let text = match floors {
        1 => "The model shows floor 1.".to_owned(),
        2 => "The model shows floors 1 and 2.".to_owned(),
        n => format!("The model shows floors 1 to {n}."),
    };
    (text, true)
}

/// Where the first stairs of the house are, once it is resolved.
fn stair_note(draft: &Draft, house: &Shown) -> Option<String> {
    let built = house.storeys.first()?.up.as_ref()?.side;
    let name = |side: Side| format!("{side:?}").to_lowercase();
    match draft.current.choice.stair {
        None => Some(format!("The first stairs are on the {}.", name(built))),
        Some(side) if side != built => Some(format!(
            "No space on the {}. They are on the {}.",
            name(side),
            name(built)
        )),
        Some(_) => None,
    }
}

/// Letters which fit in one of the two lines of the panel. 49 of them already
/// take its full width.
const LINE: usize = 48;

/// The panel has two lines for this. A longer detail keeps both.
fn with_note(detail: String, note: Option<(String, bool)>) -> (String, bool) {
    match note {
        Some((text, false)) => (text, false),
        Some((text, true)) if detail.chars().count() <= LINE => (format!("{detail}\n{text}"), true),
        _ => (detail, true),
    }
}

/// What will be built on this floor, from the house of the drawing or of a
/// settled change to it.
fn show_contents(overlay: &mut Floorplan, storey: &Storey) {
    overlay.glass.clone_from(&storey.glass);
    overlay.furniture.clone_from(&storey.furniture);
    overlay.water.clone_from(&storey.water);
    [overlay.stair_up, overlay.stair_down] = [&storey.up, &storey.down].map(|s| {
        s.as_ref().map(|s| Stair {
            area: s.area,
            walk: s.walk,
            steps: s.steps,
        })
    });
    for ((_, floor), ground) in overlay.labels.iter_mut().zip(&storey.floors) {
        *floor = match ground {
            Some(Ground::Oak) => "Oak",
            Some(Ground::Stone) => "Stone",
            Some(Ground::Marble) => "Marble",
            None => *floor,
        };
    }
}

pub(super) fn sheet(
    draw: &Drawing,
    draft: &Draft,
    plan: &Plan,
    ok: bool,
    flight: super::FlightView,
    house: Option<&Shown>,
) -> Floorplan {
    let mut overlay = floorplan(draw, &draft.current, plan, ok);
    if let Some(storey) = house.and_then(|h| h.storeys.get(draft.level())) {
        show_contents(&mut overlay, storey);
    }
    overlay.level = draft.level();
    overlay.count = draft.floors();
    show_guide(&mut overlay, flight, draw);
    overlay
}

fn floorplan(draw: &Drawing, layout: &Layout, plan: &Plan, ok: bool) -> Floorplan {
    use super::super::mansionplan::Entrance;

    let rect = |r: Rect| [r.min[0], r.min[1], r.max[0], r.max[1]];
    let provisional = draw.provisional();
    let extra = provisional.filter(|(edit, _)| !plan.rooms.iter().any(|r| r.id == edit.id));
    let rooms = plan
        .rooms
        .iter()
        .map(|&room| match provisional {
            Some((edit, _)) if room.id == edit.id => edit,
            _ => room,
        })
        .chain(extra.map(|(room, _)| room));
    let active = provisional
        .map(|(r, _)| r.floor)
        .or_else(|| draw.preview())
        .or_else(|| {
            let i = draw.selected(layout)?;
            plan.rooms.get(i).map(|r| r.floor)
        });
    let width = |room: super::super::mansionplan::Room, center: [f32; 2]| {
        let r = room.floor;
        let along = usize::from(center[0] == r.min[0] || center[0] == r.max[0]);
        room.spec.door.size(r.max[along] - r.min[along]).0
    };
    let (doors, door_widths) = plan
        .doors
        .iter()
        .filter_map(|d| match (d.entrance, provisional) {
            (Entrance::Vehicle(_) | Entrance::GarageSide, _) => None,
            (Entrance::Room(id), Some((room, c))) if id == room.id => Some((c, width(room, c))),
            _ => Some((d.span.center(), d.span.high - d.span.low)),
        })
        // A freshly drawn room always starts with a single door.
        .chain(
            draw.proposed_door()
                .filter(|_| ok)
                .map(|c| (c, super::super::mansionplan::RoomDoor::Single.size(3.).0)),
        )
        .chain(extra.filter(|_| ok).map(|(r, c)| (c, width(r, c))))
        .unzip();
    Floorplan {
        count: 1,
        wall: draw.wall(),
        bounds: rect(plan.house),
        cursor: draw.cursor(),
        active: active.map(rect),
        invalid: !ok,
        doors,
        door_widths,
        rooms: rooms.clone().map(|r| rect(r.floor)).collect(),
        labels: rooms
            .map(|r| (room_label(r.spec.kind), draw.floor_word(layout, r)))
            .collect(),
        ..Floorplan::default()
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Revision {
    /// Persist the selected floor without changing undo or redo.
    Browse,
    Edit,
    Undo,
    Redo,
}

impl Revision {
    pub fn unavailable(self) -> &'static str {
        match self {
            Self::Redo => "No later change on this visit.",
            _ => "No earlier change on this visit.",
        }
    }
}

pub(super) struct Session {
    pub player: [u64; 2],
    pub generation: u64,
    pub cursor: usize,
    pub angle: usize,
    pub close_up: bool,
    history: Vec<Draft>,
    future: Vec<Draft>,
    pub warning: Option<&'static str>,
    /// Said until the next key, and no reason to change anything.
    pub notice: Option<&'static str>,
    pub drawing: Option<Drawing>,
    pub confirm: Option<Field>,
    /// The player asked for another floor while the house was being resolved.
    pub adding: bool,
    /// How many floors the model of the whole house shows, if not all.
    pub model: Option<usize>,
}
impl Session {
    pub fn open(player: [u64; 2], generation: u64) -> Self {
        Self {
            player,
            generation,
            cursor: 0,
            angle: 0,
            close_up: false,
            history: Vec::new(),
            future: Vec::new(),
            warning: None,
            notice: None,
            drawing: None,
            confirm: None,
            adding: false,
            model: None,
        }
    }
    /// A roof of an earlier version stays in the drawing until there is a
    /// builder for it. Say once what the house gets, by design slot.
    pub fn tell_roof(&mut self, draft: &Draft, told: &mut [bool; 3]) {
        if draft.current.roof != Roof::Flat && !std::mem::replace(&mut told[draft.index], true) {
            self.notice = Some(FLAT_ROOF);
        }
    }
    pub fn select(&mut self, draft: &Draft, key: Input) -> Field {
        self.cursor = (self.cursor as i64 + i64::from(key.department))
            .rem_euclid(draft.count() as i64) as usize;
        if key.accept
            || key.department != 0
            || key.select != 0
            || key.catalog
            || key.store
            || key.reset
        {
            self.warning = None;
            self.notice = None;
            self.adding = false;
        }
        let field = draft.field(self.cursor);
        // A close-up follows the room rows only. Drawing owns its overhead
        // projection, and history may replace the entire floor.
        if field.room_index().is_none() || key.accept || key.catalog || key.store || key.reset {
            self.close_up = false;
        }
        field
    }
    pub(super) fn focused_room(&self, draft: &Draft) -> Option<usize> {
        if !self.close_up || self.drawing.is_some() || self.confirm.is_some() {
            return None;
        }
        draft
            .field(self.cursor)
            .room_index()
            .filter(|&i| i < draft.rooms())
    }
    pub fn target(&self, revision: Revision) -> Option<&Draft> {
        match revision {
            Revision::Edit | Revision::Browse => None,
            Revision::Undo => self.history.last(),
            Revision::Redo => self.future.last(),
        }
    }
    /// Called only after validation and the slot write both succeeded.
    /// A cancelled move or a rejected door must never consume a revision.
    pub fn record(&mut self, revision: Revision, previous: Draft) {
        match revision {
            Revision::Undo => {
                self.history.pop();
                self.future.push(previous);
                return;
            }
            Revision::Redo => {
                self.future.pop();
            }
            Revision::Browse => return,
            Revision::Edit => self.future.clear(),
        }
        if self.history.len() == 24 {
            self.history.remove(0);
        }
        self.history.push(previous);
    }
    /// The detail of a row and the one note which the panel has space for. A
    /// refusal comes first. A full house has a note on every row, so while the
    /// roof is on the player reads before it why floors are missing on the table.
    fn with_notes(
        &self,
        draft: &Draft,
        field: Field,
        detail: String,
        house: Option<&Shown>,
    ) -> (String, bool) {
        let detail = match field {
            Field::Stair => house.and_then(|h| stair_note(draft, h)).unwrap_or(detail),
            _ => detail,
        };
        let left_out = house.and_then(|h| note(draft, h, field.room_index()));
        let space = || Some((draft.floor_space(house)?, true));
        let floor = field == Field::Floor;
        let left_out = left_out.or_else(|| floor.then(space).flatten());
        let refused = left_out.as_ref().is_some_and(|n| !n.1);
        let model = self.model.filter(|_| !refused).map(partial_model);
        with_note(detail, model.or(left_out))
    }
    pub fn show(
        &self,
        draft: &Draft,
        plan: &Plan,
        lifted: bool,
        ready: bool,
        flight: super::FlightView,
        house: Option<&Shown>,
    ) {
        // The house says the same once it is resolved.
        let warning = |b: Blocked| refusal(draft.floors(), Some(b.level), &b.advice());
        const CONTROLS: &[Prompt] = &[
            ("D-Pad U/D", "↑ ↓", "Option"),
            ("D-Pad L/R", "← →", "Change"),
            ("A", "Enter", "Draw"),
            ("Y", "F", "Roof"),
            ("X", "X", "Undo"),
            ("B", "Backspace", "Done"),
        ];
        const RESTORE: &[Prompt] = &[
            CONTROLS[0],
            CONTROLS[1],
            CONTROLS[2],
            CONTROLS[3],
            CONTROLS[4],
            ("RS Click", "C", "Redo"),
            CONTROLS[5],
        ];
        const fn room_controls(label: &'static str) -> [Prompt; 8] {
            [
                CONTROLS[0],
                CONTROLS[1],
                CONTROLS[2],
                CONTROLS[3],
                ("LS Click", "Ctrl", label),
                CONTROLS[4],
                CONTROLS[5],
                RESTORE[5],
            ]
        }
        const DETAIL: &[Prompt] = &room_controls("Close-up");
        const WHOLE: &[Prompt] = &room_controls("Full model");
        if let Some(draw) = &self.drawing {
            let (title, detail, controls, ok) = draw.hint(&draft.current, !self.future.is_empty());
            // What the room really got, as soon as that is known.
            let main = draw.set_of().zip(house).and_then(|(i, h)| {
                let mut all = h.main.iter();
                all.find(|m| (m.0, m.1) == (draft.level(), i))
            });
            let title = main.map_or(title, |m| set_title(m.2));
            architect_overlay::publish(Some(sheet(draw, draft, plan, ok, flight, house)));
            // Keep room placement errors and the user's ability to correct
            // an existing layout even if there is no place for the stairs.
            let (detail, ok) = if let Some(step) = draw.stair_hint() {
                (step, ok)
            } else if !ok {
                (detail, false)
            } else if let Err(blocked) = flight {
                let refused = house.and_then(|h| h.refused.as_ref());
                let advice = refused.filter(|r| r.stairs().is_some());
                let advice = advice.map(|r| r.sentence(draft.floors()));
                (advice.unwrap_or_else(|| warning(blocked)), false)
            } else {
                let empty = detail.contains("empty  ·");
                let room = draw.selected(&draft.current);
                let wall = draw.wall();
                let mut note = house.filter(|_| !empty).and_then(|h| {
                    let whole = note(draft, h, room);
                    if matches!(whole, Some((_, false))) {
                        return whole;
                    }
                    let closed = wall.and_then(|wall| wall_note(draft, h, wall));
                    closed.or(whole)
                });
                let model = self.model.filter(|_| !empty);
                note = note.or_else(|| model.map(partial_model));
                // Whether the set fits is known only then.
                if house.is_none() && draw.set_of().is_some() {
                    note = Some((BUILDING.into(), true));
                }
                with_note(detail, note)
            };
            ui::architect_hint(title, detail, controls, ok);
            return;
        }
        architect_overlay::publish(None);
        if let Some(field) = self.confirm {
            let (total, extra) = draft.estimate();
            let (title, detail) = if field == Field::Floor {
                let cost = extra.unwrap_or(0);
                let next = draft.floors() + 1;
                let price = format!(
                    "{} more · {} total. Free to plan.",
                    money(cost),
                    money(total + cost)
                );
                let space = draft.floor_space(house).map(|s| (s, true));
                (format!("Add floor {next}?"), with_note(price, space).0)
            } else {
                (
                    format!("Remove floor {}?", draft.floors()),
                    draft.removal_note(),
                )
            };
            ui::architect_hint(
                title,
                detail,
                &[("A", "Enter", "Confirm"), ("B", "Backspace", "Cancel")],
                true,
            );
            return;
        }
        let field = draft.field(self.cursor);
        let (name, detail) = draft.describe(field, self.angle, house);
        let title = format!("{name}  |  {} / {}", self.cursor + 1, draft.count());
        let (detail, valid) = if let Some(w) = self.warning {
            (w.to_string(), false)
        } else if let Some(n) = self.notice {
            (n.to_string(), true)
        } else if !ready {
            (BUILDING.into(), true)
        } else if let (Field::Stair | Field::View, Err(blocked)) = (field, flight)
            && house.is_none_or(|h| h.refused.is_none())
        {
            (warning(blocked), false)
        } else {
            self.with_notes(draft, field, detail, house)
        };
        const LEVEL: Prompt = ("D-Pad L/R", "← →", "Switch floor");
        const ADD: Prompt = ("Y", "F", "Add floor");
        const REMOVE: Prompt = ("A", "Enter", "Remove");
        const UP: Prompt = ("D-Pad Up", "↑", "Add floors");
        const DOWN: Prompt = ("D-Pad Down", "↓", "More options");
        const FLOORS: &[Prompt] = &[
            CONTROLS[0],
            LEVEL,
            CONTROLS[2],
            ADD,
            CONTROLS[4],
            CONTROLS[5],
        ];
        const FLOORS_REDO: &[Prompt] = &[
            CONTROLS[0],
            LEVEL,
            CONTROLS[2],
            ADD,
            CONTROLS[4],
            RESTORE[5],
            CONTROLS[5],
        ];
        const TOP: &[Prompt] = &[
            CONTROLS[0],
            LEVEL,
            CONTROLS[2],
            CONTROLS[4],
            RESTORE[5],
            CONTROLS[5],
        ];
        const REMOVE_TOP: &[Prompt] = &[
            CONTROLS[0],
            REMOVE,
            CONTROLS[3],
            CONTROLS[4],
            RESTORE[5],
            CONTROLS[5],
        ];
        const FIRST: &[Prompt] = &[
            UP,
            DOWN,
            CONTROLS[1],
            CONTROLS[2],
            CONTROLS[3],
            CONTROLS[4],
            CONTROLS[5],
        ];
        let controls = match field {
            Field::Room(_) | Field::Opening(_) if lifted && (ready || self.close_up) => {
                let prompts = if self.close_up { WHOLE } else { DETAIL };
                if self.future.is_empty() {
                    &prompts[..7]
                } else {
                    prompts
                }
            }
            Field::Floor if draft.next_floor(house).is_err() => TOP,
            Field::Floor if self.future.is_empty() => FLOORS,
            Field::Floor => FLOORS_REDO,
            Field::RemoveFloor => REMOVE_TOP,
            Field::Layout if self.future.is_empty() => FIRST,
            _ if self.future.is_empty() => CONTROLS,
            _ => RESTORE,
        };
        ui::architect_hint(title, detail, controls, valid);
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::mansionplan::{RoomDoor, RoomKind, edit::Windows};
    use super::*;

    #[test]
    fn the_desk_says_which_floors_a_partial_model_shows() {
        let said = |n| with_note("Limestone".into(), Some(partial_model(n))).0;
        assert_eq!(said(1), "Limestone\nThe model shows floor 1.");
        assert_eq!(said(2), "Limestone\nThe model shows floors 1 and 2.");
        assert_eq!(said(3), "Limestone\nThe model shows floors 1 to 3.");
        assert!((1..=MAX_FLOORS).all(|n| partial_model(n).0.chars().count() <= LINE));
    }

    #[test]
    fn a_full_house_says_which_floors_stand_there_while_the_roof_is_on() {
        use super::super::super::mansiontrial::{shown, shown_as};
        use super::super::{Site, model};
        let layouts = model::tests::high(24, 28, 0, Windows::Some);
        assert_eq!(layouts.len(), SOLD_FLOORS);
        let mut draft = Draft {
            current: layouts[0].clone(),
            ..Draft::default()
        };
        draft.levels[0].inactive = layouts[1..].to_vec();
        let house = shown(&layouts);
        assert!(house.refused.is_none(), "{:?}", house.refused);
        assert!(!house.missing.is_empty());
        let site = Site {
            floor: [0.; 3],
            yaw: 0.,
        };
        let plan = draft.current.plan().unwrap();
        let floors = model::views(site, &plan, 0, &house).unwrap().floors;
        let line = partial_model(floors.expect("the whole house on the table")).0;

        let [mut off, mut on] = [(); 2].map(|_| Session::open([0; 2], 0));
        (off.model, on.model) = (None, floors);
        let single = shown_as(&layouts, None, false);
        let why = single.refused.as_ref().expect("a house of single parts");
        let mut told = 0;
        for field in (0..draft.count()).map(|i| draft.field(i)) {
            let say = |s: &Session, house: &Shown| {
                let detail = draft.describe(field, 0, Some(house)).1;
                s.with_notes(&draft, field, detail, Some(house))
            };
            let (before, now) = (say(&off, &house), say(&on, &house));
            println!("{field:?}: {before:?}\n    {now:?}");
            assert!(before.1 && now.1 && !before.0.contains(&line));
            // Nothing else changes, and a detail of two lines keeps both.
            match before.0.split_once('\n') {
                Some((detail, note_of)) => {
                    let own = note(&draft, &house, field.room_index()).unwrap();
                    assert_eq!(
                        (note_of, now.0),
                        (own.0.as_str(), format!("{detail}\n{line}"))
                    );
                    told += 1;
                }
                None => assert_eq!(before, now),
            }
            assert_eq!(say(&on, &single), (why.sentence(SOLD_FLOORS), false));
        }
        assert_eq!(told, draft.count(), "a row does not say it");
    }

    /// OfficeChoices.ps1 counts these rows from the top.
    #[test]
    fn style_and_view_keep_their_rows_on_every_floor() {
        let mut draft = Draft::default();
        for _ in 0..3 {
            assert_eq!(draft.field(0), Field::Layout);
            assert_eq!(draft.field(5), Field::Style);
            assert_eq!(draft.field(6), Field::HallFloor);
            assert_eq!(draft.field(7), Field::Light);
            assert_eq!(draft.field(8), Field::Garden);
            assert_eq!(draft.field(14), Field::View);
            draft.add_floor().unwrap();
        }
    }

    #[test]
    fn a_note_fits_one_line_and_names_the_floor_and_the_room() {
        use super::super::super::mansiontrial::{Garden, shown};
        let mut draft = Draft::default();
        let whole = shown(std::slice::from_ref(&draft.current));
        let tank = |level, room, why| Missing::Tank { level, room, why };
        assert_eq!(note(&draft, &whole, None), None);
        draft.current.choice.garden = Some(Garden::HotTub);
        let source = Layout::from_design(&Design::default()).unwrap().rooms[0];
        for floors in 1..=3 {
            if floors > 1 {
                draft.add_floor().unwrap();
            }
            let level = floors - 1;
            for &kind in super::super::draw::KINDS {
                for count in [1, 16] {
                    draft.current.rooms = vec![source; count];
                    for p in &mut draft.current.rooms {
                        p.room.spec.kind = kind;
                    }
                    let last = count - 1;
                    for missing in [
                        Missing::Room(level, last),
                        Missing::Space(level, last),
                        Missing::Upgrade(level, last),
                        Missing::Floor(level, last),
                        Missing::Wide(level, last),
                        Missing::Tight(level, last),
                        Missing::Wall(level, last),
                        Missing::Lamp(level, last),
                        tank(level, last, None),
                        tank(level, last, Some(Unfit::Small)),
                        tank(level, last, Some(Unfit::Wide)),
                        tank(level, last, Some(Unfit::Door)),
                        Missing::Hall,
                        Missing::Garage,
                        Missing::Entrance { full: true },
                        Missing::Entrance { full: false },
                        Missing::Garden { full: true },
                        Missing::Garden { full: false },
                    ] {
                        let house = Shown {
                            missing: vec![missing],
                            ..whole.clone()
                        };
                        let (text, ok) = note(&draft, &house, None).unwrap();
                        // Two more fit where a number takes the place of a name.
                        let numbered = usize::from(text.contains(&format!("oom {count} ")));
                        assert!(ok && text.chars().count() <= LINE + 2 * numbered, "{text}");
                        assert!(text.ends_with('.') && !text.contains("object"));
                        let house_wide = matches!(
                            missing,
                            Missing::Hall
                                | Missing::Garage
                                | Missing::Entrance { .. }
                                | Missing::Garden { .. }
                        );
                        if house_wide {
                            continue;
                        }
                        assert_eq!(text.contains(&format!("Floor {floors} ")), floors > 1);
                        let number = text.to_lowercase().contains(&format!("room {count} "));
                        assert!(number || (count == 1 && text.contains(room_label(kind))));
                    }
                    // The row of a wall which gets no glass names the room.
                    let end = match kind {
                        RoomKind::Aquarium => " needs this wall for its tank.",
                        _ => " keeps this wall closed.",
                    };
                    let mut house = Shown {
                        closed: vec![(level, last, 1), (level + 1, 0, 2)],
                        ..whole.clone()
                    };
                    let (text, ok) = wall_note(&draft, &house, 1).unwrap();
                    assert!(ok && text.chars().count() <= LINE, "{text}");
                    assert!(text.ends_with(end), "{text}");
                    for other in [0, 2, 3] {
                        assert_eq!(wall_note(&draft, &house, other), None);
                    }
                    house.closed.push((level, 0, 1));
                    let (text, _) = wall_note(&draft, &house, 1).unwrap();
                    assert_eq!(text, "2 rooms keep their part of it closed.");
                }
            }
        }
        // The room the player looks at goes first.
        let mut house = Shown {
            missing: vec![Missing::Room(0, 0), Missing::Space(2, 4)],
            tanks: vec![(2, 15), (1, 4)],
            main: Vec::new(),
            ..whole
        };
        let said = |house: &Shown, room| note(&draft, house, room).unwrap().0;
        let own = "Floor 3 room 5 stays empty. Make it larger.";
        assert_eq!(said(&house, Some(4)), own);
        // A tank is only spoken of beside its own room.
        let tank = "Floor 3 room 16 has a tank along its wall.";
        assert!(tank.len() <= LINE);
        assert_eq!(said(&house, Some(15)), tank);
        let other = said(&house, None);
        assert!(other.starts_with("House is full. "), "{other}");
        // Several empty rooms are counted, and what helps has its number.
        house.missing = vec![Missing::Hall, Missing::Room(0, 0), Missing::Room(2, 1)];
        assert_eq!(said(&house, None), "House is full. 2 rooms stay empty.");
        (house.space.garage, house.space.furnishes) = (Some(43), true);
        let help = "2 rooms stay empty. No garage adds 43 pieces.";
        assert_eq!(said(&house, None), help);
        house.missing.pop();
        let help = "1 room stays empty. No garage adds 43 pieces.";
        assert_eq!(said(&house, None), help);
        // The board shows the third floor, so this is another room.
        assert_eq!(said(&house, Some(0)), help);
        house.missing[1] = Missing::Entrance { full: true };
        let help = "The hall stays empty. No garage adds 43 pieces.";
        assert_eq!(said(&house, None), help);
        house.space.furnishes = false;
        let full = "House is full. The entrance hall stays empty.";
        assert_eq!(said(&house, None), full);
        assert!([help, full].iter().all(|t| t.len() <= LINE));
        house.missing.clear();
        assert_eq!(said(&house, Some(15)), tank);
        assert_eq!(note(&draft, &house, Some(4)), None);
        let long = "x".repeat(LINE + 1);
        assert_eq!(
            with_note(long.clone(), Some((tank.into(), true))),
            (long, true)
        );
    }

    #[test]
    fn a_house_which_cannot_be_built_says_so_on_the_desk() {
        use super::super::super::mansionplan::edit::Edge;
        use super::super::super::mansiontrial::{Refusal, generated, shown};
        let mut draft = Draft::default();
        draft.add_floor().unwrap();
        // The stairs find a place in nearly every drawing. A house can be too
        // small for them, and a room can take the whole upper floor.
        let two = |w, d| {
            let l = Layout::blank(w, d, draft.current.garage).with_bays(0);
            let upstairs = true;
            vec![l.clone(), Layout { upstairs, ..l }]
        };
        let mut full = two(8, 10);
        let mut room = Layout::from_design(&Design::default()).unwrap().rooms[0];
        room.room.floor = Rect::between([-4., 3.], [4., 10.]);
        (room.door_edge, room.offset_m) = (Edge::Front, 0.);
        full[1].rooms.push(room);
        let blocked = [(0, two(6, 6)), (0, full)];
        assert!(blocked.iter().all(|b| shown(&b.1).refused.is_some()));
        let mut seen = Vec::new();
        for (seed, layouts) in blocked.into_iter().chain(generated()) {
            let house = shown(&layouts);
            let Some(why) = &house.refused else { continue };
            let (text, ok) = note(&draft, &house, None).unwrap();
            assert!(!ok && text.contains("cannot be built. "), "seed {seed}");
            assert!(
                text.chars().count() <= 2 * LINE && text.ends_with('.'),
                "{text}"
            );
            // Nothing of the builder's own words reaches the player.
            for word in ["object", "shell", "finished", "pool", ":"] {
                assert!(!text.contains(word), "{text}");
            }
            assert_eq!(
                with_note("Any row".into(), Some((text.clone(), ok))),
                (text, false)
            );
            seen.push(why.why.clone());
        }
        println!("{seen:?}");
        let full = "floor 2: the finished shell needs 251 of 240 objects";
        let r = Refusal::of(&[], &[], full.into());
        assert_eq!(r.level, Some(1));
        let house = Shown {
            refused: Some(r),
            ..shown(std::slice::from_ref(&draft.current))
        };
        assert_eq!(
            note(&draft, &house, None).unwrap().0,
            "Floor 2 cannot be built. Remove it or make the house smaller."
        );
    }

    /// The longest words of the stairs keep to the two lines of the panel and
    /// use the names of the rooms on the board.
    #[test]
    fn what_blocks_the_stairs_has_the_name_it_has_on_the_board() {
        use super::super::super::mansionplan::{
            Entrance, RoomId, RoomKind, Row, flight::Issue, walls::WallError,
        };
        let id = RoomId {
            side: Side::Left,
            pair: 0,
            row: Row::Front,
        };
        let text = |issue, kind| {
            let blocked = Blocked {
                level: MAX_FLOORS - 1,
                issue,
                kind,
                place: None,
            };
            let text = refusal(MAX_FLOORS, Some(blocked.level), &blocked.advice());
            assert!(text.starts_with("Floor 19 cannot be built. "), "{text}");
            // The first line ends at a space, at most this far from its end.
            assert!(text.chars().count() <= 2 * LINE - 14, "{text}");
            text
        };
        for &kind in KINDS {
            for issue in [Issue::Room(id), Issue::Door(Entrance::Room(id))] {
                let text = text(issue, Some(kind));
                let label = room_label(kind).to_lowercase();
                assert!(kind == RoomKind::Empty || text.contains(&label), "{text}");
            }
        }
        for issue in [
            Issue::Door(Entrance::Front(FrontDoor::Pivot)),
            Issue::Door(Entrance::Garden),
            Issue::Door(Entrance::HouseSide),
            Issue::Space,
            Issue::Wall,
            Issue::Layout(LayoutError::UnreachableFloor),
            Issue::Walls(WallError::InvalidGeometry),
        ] {
            text(issue, None);
        }
    }

    #[test]
    fn blocked_stairs_leave_no_direction_or_legacy_landing_on_the_sheet() {
        use super::super::super::mansionplan::flight::Issue;
        let (draw, layout, plan) = drawing();
        let mut panel = floorplan(&draw, &layout, &plan, true);
        let blocked = Blocked {
            level: 0,
            issue: Issue::Space,
            kind: None,
            place: None,
        };
        // A previous correction cannot leave an outline on a fresh sheet.
        panel.landing = Some([0.61, 3.349, 2.59, 8.09]);
        show_guide(&mut panel, Err(blocked), &draw);
        assert!(panel.stair_up.is_none() && panel.stair_down.is_none() && panel.landing.is_none());
    }

    /// The front door, the garden door and the garage move past the rooms of
    /// many drawings. No row takes a place which the walls would block.
    #[test]
    fn no_row_puts_a_door_where_the_walls_block_it() {
        use super::super::{draw::sound, lines_of, save};
        let (mut drawings, mut taken, mut refused, mut past) = (0, 0, 0, 0);
        for (seed, layouts) in super::super::super::mansiontrial::generated() {
            // The desk would not load the others either.
            let Some(first) = save::read(&lines_of(&layouts)) else {
                continue;
            };
            drawings += 1;
            for f in FIELDS.iter().copied() {
                if matches!(f, Field::Layout | Field::View) {
                    continue;
                }
                for by in [-1, 1] {
                    let mut d = first.clone();
                    for _ in 0..6 {
                        let mut next = d.clone();
                        if next.change(f, by).is_ok() {
                            taken += 1;
                            let mut near = d.clone();
                            near.alter(f, by).unwrap();
                            past += usize::from(near != next);
                            for (a, b) in d.layouts().zip(next.layouts()) {
                                // The caller refuses what has no plan.
                                let shut = |l| sound(l).is_err_and(|e| blocked(&e));
                                assert!(sound(a).is_err() || !shut(b), "{seed} {f:?}");
                            }
                            d = next;
                        } else {
                            let mut free = d.clone();
                            refused += usize::from(free.alter(f, by).is_ok());
                            break;
                        }
                    }
                }
            }
        }
        println!("{drawings}: {taken} changes, {past} past a wall, {refused} refused by its walls");
        assert!(taken > 1000 && past > 0);
    }

    /// The board draws the stairs of the house itself, on the side the player
    /// chose, and says so.
    #[test]
    fn the_player_chooses_the_side_of_the_stairs_and_the_board_shows_it() {
        use super::super::super::mansiontrial::shown;
        use super::super::{Flights, save};
        let mut draft = Draft::default();
        assert!((0..draft.count()).all(|i| draft.field(i) != Field::Stair));
        draft.add_floor().unwrap();
        let row = draft.floor_row() - 2;
        assert_eq!(draft.field(row), Field::Stair);
        let mut texts = Vec::new();
        for wish in [None, Some(Side::Left), Some(Side::Right)] {
            assert_eq!(draft.current.choice.stair, wish);
            assert!(draft.layouts().all(|l| l.choice.stair == wish));
            assert_eq!(save::read(&save::lines(&draft)).as_ref(), Some(&draft));
            let layouts: Vec<_> = draft.layouts().cloned().collect();
            let house = shown(&layouts);
            // Beside the garage unless the player wants it somewhere else.
            let side = wish.unwrap_or(draft.current.garage.side);
            let (title, detail) = draft.describe(Field::Stair, 0, None);
            let detail = stair_note(&draft, &house).unwrap_or(detail);
            assert!(title.chars().count().max(detail.chars().count()) <= LINE);
            texts.push(title);
            let mut walks = Vec::new();
            for level in [0, 1] {
                while draft.level() != level {
                    draft.switch_floor(1);
                }
                let plan = draft.current.plan().unwrap();
                let flight = Flights::prepare(&draft, &plan, None).unwrap().view(level);
                let board = |house| {
                    let draw = Drawing::new(&draft.current);
                    sheet(&draw, &draft, &plan, true, flight, house)
                };
                // No guess while the house is still being resolved.
                let early = board(None);
                assert!(early.stair_up.is_none() && early.stair_down.is_none());
                let panel = board(Some(&house));
                let (here, none) = match level {
                    0 => (panel.stair_up, panel.stair_down),
                    _ => (panel.stair_down, panel.stair_up),
                };
                assert!(none.is_none());
                let stair = here.unwrap();
                assert_eq!(stair.area[0] < 0., side == Side::Left, "{wish:?}");
                walks.push(stair.walk);
            }
            assert_eq!(walks[0], walks[1].map(|v| -v));
            draft.change(Field::Stair, 1).unwrap();
        }
        assert_eq!(texts, ["Stairs: Auto", "Stairs: Left", "Stairs: Right"]);
        // A room where they would go sends them to the other side.
        draft.change(Field::Stair, 1).unwrap();
        assert_eq!(draft.current.choice.stair, Some(Side::Left));
        let mut room = drawing().1.rooms[0];
        room.room.floor = Rect::between([-8., 4.], [-1., 10.]);
        room.door_edge = super::super::super::mansionplan::edit::Edge::Left;
        room.offset_m = 0.;
        draft.current.rooms.push(room);
        let layouts: Vec<_> = draft.layouts().cloned().collect();
        let note = stair_note(&draft, &shown(&layouts)).unwrap();
        assert_eq!(note, "No space on the left. They are on the right.");
        assert!(note.chars().count() <= LINE);
    }

    #[test]
    fn floor_quotes_are_cumulative_and_strictly_increase_until_the_budget_is_full() {
        assert_eq!(quote(1, 250_000), (0, Some(250_000)));
        assert_eq!(quote(2, 250_000), (250_000, Some(375_000)));
        assert_eq!(quote(3, 250_000), (625_000, Some(562_500)));
        assert_eq!(quote(2, 1), (1, Some(2)));
        assert_eq!(quote(2, 1_000_000_000), (1_000_000_000, None));
        assert_eq!(quote(1, u32::MAX), (0, None));
        for base in [1, 250_000] {
            let (mut sum, mut previous) = (0, 0);
            for count in 1..MAX_FLOORS {
                let (total, next) = quote(count, base);
                let price = next.unwrap();
                assert_eq!(total, sum);
                assert!(price > previous);
                previous = price;
                sum += price;
                assert!(sum <= 1_000_000_000);
            }
            assert_eq!(quote(MAX_FLOORS, base), (sum, None));
        }
    }

    #[test]
    fn removal_hint_only_prompts_a_switch_below_the_top_floor() {
        let mut d = Draft::default();
        d.add_floor().unwrap();
        assert!(
            d.describe(Field::RemoveFloor, 0, None)
                .1
                .starts_with("Floor 2 · Empty")
        );
        d.current.rooms.push(drawing().1.rooms[0]);
        assert_eq!(
            d.describe(Field::RemoveFloor, 0, None).1,
            "Floor 2 · 1 room · Undo restores this floor."
        );
        d.switch_floor(-1);
        assert_eq!(
            d.describe(Field::RemoveFloor, 0, None).1,
            "Switch to floor 2 to remove it."
        );
        d.switch_floor(1);
        assert!(
            d.describe(Field::RemoveFloor, 0, None)
                .1
                .contains("1 room · Undo")
        );
    }

    #[test]
    fn switching_levels_in_both_directions_keeps_the_middle_room_in_its_slot() {
        use super::super::save;
        let mut d = Draft::default();
        let ground = d.current.clone();
        d.add_floor().unwrap();
        d.current.rooms.push(drawing().1.rooms[0]);
        let middle = d.current.clone();
        assert_eq!(middle.plan().unwrap().doors.len(), 1);
        d.add_floor().unwrap();
        let top = d.current.clone();
        for (dir, index, expected) in [
            (-1, 1, &middle),
            (-1, 0, &ground),
            (-1, 2, &top),
            (1, 0, &ground),
            (1, 1, &middle),
            (1, 2, &top),
        ] {
            d.change(Field::Floor, dir).unwrap();
            assert_eq!(d.level(), index);
            assert_eq!(&d.current, expected);
            assert_eq!(d.layouts().next(), Some(&ground));
            assert_eq!(save::read(&save::lines(&d)).as_ref(), Some(&d));
        }
        let mut s = Session::open([0; 2], 1);
        s.record(Revision::Edit, d.clone());
        d.remove_top();
        assert_eq!(d.current, middle);
        assert_eq!(s.target(Revision::Undo).unwrap().current, top);
        d.remove_top();
        d.remove_top();
        assert_eq!(d, Draft::default());
    }

    #[test]
    fn adding_a_level_refuses_to_cut_a_landing_through_a_room() {
        let mut d = Draft::default();
        d.current = drawing().1;
        d.current.rooms[0].room.floor = Rect::between([-3., 1.], [1., 5.]);
        let before = d.clone();
        assert!(d.add_floor().is_err());
        assert_eq!(d, before);
    }

    #[test]
    fn a_house_goes_without_its_garage_and_gets_the_same_one_back() {
        use super::super::save;
        let mut d = Draft::default();
        d.current = drawing().1;
        d.current.garage.attachment = Attachment::Detached;
        d.add_floor().unwrap();
        let before = d.clone();
        assert_eq!(d.field(1), Field::Bays);
        while d.current.garage.bays > 0 {
            d.change(Field::Bays, 1).unwrap();
        }
        assert!(d.layouts().all(|l| l.garage.bays == 0));
        assert_eq!(d.validate_levels(), Ok(()));
        assert_eq!(save::read(&save::lines(&d)), Some(d.clone()));
        // There is nothing left to place, and no other row is gone.
        let of_garage = [Field::Garage, Field::Side, Field::GaragePosition];
        let rows: Vec<_> = (0..before.count()).map(|i| before.field(i)).collect();
        let left: Vec<_> = (0..d.count()).map(|i| d.field(i)).collect();
        let kept = rows.iter().filter(|f| !of_garage.contains(f)).copied();
        assert_eq!(left, kept.collect::<Vec<_>>());
        for f in rows {
            let row = d.row(f).map(|i| d.field(i));
            assert_eq!(row, (!of_garage.contains(&f)).then_some(f));
        }
        // The house gets too short for the door of the old garage.
        let mut short = d.clone();
        short.current.rooms.clear();
        short.levels[0].inactive[0].rooms.clear();
        while short.current.house.max[1] > 8. {
            short.change(Field::Depth, -1).unwrap();
        }
        short.change(Field::Bays, 1).unwrap();
        assert_eq!((short.current.garage.bays, short.current.garage_y), (2, 6.));
        while d.current.garage.bays != before.current.garage.bays {
            d.change(Field::Bays, 1).unwrap();
        }
        assert_eq!(d, before);
    }

    /// In a house of models a garage takes few objects or none. The desk names a
    /// number only where the house without it has more left.
    #[test]
    fn the_desk_never_says_that_a_house_gains_by_what_it_loses() {
        use super::super::super::mansiontrial::shown_as;
        let house = |d: &Draft| shown_as(&d.layouts().cloned().collect::<Vec<_>>(), None, true);
        let mut d = Draft::default();
        d.current = drawing().1;
        for windows in [Windows::Some, Windows::Most] {
            d.current.windows = [windows; 4];
            let mut bare = d.clone();
            while bare.current.garage.bays > 0 {
                bare.change(Field::Bays, 1).unwrap();
            }
            let mut two = bare.clone();
            two.change(Field::Bays, 1).unwrap();
            let [now, free, with] = [&d, &bare, &two].map(house);
            assert!([&now, &free, &with].iter().all(|h| h.refused.is_none()));
            let text = |d: &Draft, h: &Shown| d.describe(Field::Bays, 0, Some(h)).1;
            let [adds, takes] = [text(&d, &now), text(&bare, &free)];
            println!("{windows:?}: {adds} {takes}");
            assert!(!adds.contains("adds") || free.space.left > now.space.left, "{adds}");
            assert!(!takes.contains("take") || free.space.left > with.space.left, "{takes}");
        }
    }

    /// The numbers must be the ones of the houses which the player gets, here of
    /// single parts, where each of them comes up.
    #[test]
    fn the_desk_says_what_a_garage_and_a_floor_take_from_the_furniture() {
        use super::super::super::mansiontrial::shown_as;
        let house = |d: &Draft| shown_as(&d.layouts().cloned().collect::<Vec<_>>(), None, false);
        let mut d = Draft::default();
        d.current = drawing().1;
        // With stone between its windows a floor of this house takes 70 objects,
        // and the second leaves 51, so there is no third.
        d.current.windows = [Windows::Some; 4];
        for floors in 1..=2 {
            let now = house(&d);
            let mut bare = d.clone();
            while bare.current.garage.bays > 0 {
                bare.change(Field::Bays, 1).unwrap();
            }
            let mut two = bare.clone();
            two.change(Field::Bays, 1).unwrap();
            assert_eq!(two.current.garage.bays, BAYS);
            let [free, two] = [&bare, &two].map(house);
            let (left, more) = (now.space.left, free.space.left);
            assert!(0 < left && left <= two.space.left && two.space.left < more);
            let text = |d: &Draft, h: &Shown| d.describe(Field::Bays, 0, Some(h)).1;
            let garage = more - left;
            assert_eq!(
                text(&d, &now),
                format!("Furniture space: {left} pieces. No garage adds {garage}.")
            );
            let garage = more - two.space.left;
            assert_eq!(
                text(&bare, &free),
                format!("Furniture space: {more} pieces. 2 bays take {garage}.")
            );
            let mut taller = d.clone();
            taller.add_floor().unwrap();
            let next = house(&taller);
            let line = d.floor_space(Some(&now));
            assert_eq!(line.is_none(), floors == 2);
            assert_eq!(line.is_none(), next.refused.is_some());
            if let Some(line) = line {
                let (n, floor) = (floors + 1, left - next.space.left);
                let said = format!("Furniture space: {left} pieces. Floor {n} takes {floor}.");
                assert_eq!(line, said);
                assert!(line.chars().count() <= LINE, "{line}");
            }
            assert!(text(&d, &now).chars().count() <= LINE);
            // The row of a house which has a plot only without a garage.
            let mut shut = free.clone();
            (shut.space.shut, shut.space.garage) = (true, None);
            assert_eq!(text(&bare, &shut), NO_GARAGE);
            assert!(NO_GARAGE.chars().count() <= LINE);
            // Without a result there is no number.
            assert_eq!(d.floor_space(None), None);
            assert!(!d.describe(Field::Bays, 0, None).1.contains("pieces"));
            d = taller;
        }
    }

    /// Earlier versions offered pitched roofs, which nobody builds yet.
    /// What the player picks for the garden is in the finished house, or the
    /// row says why it is not and what helps.
    #[test]
    fn a_chosen_garden_is_built_or_its_row_tells_why() {
        use super::super::super::mansiontrial::{Garden, Part, generated, shown};
        use super::super::mm3;
        let words = |d: &Draft, house: &Shown| d.describe(Field::Garden, 0, Some(house)).1;
        let pieces = [
            (Garden::Sunbeds, "prop_am_lounger_26a"),
            (Garden::Fountain, "prop_am_garden_fountain_01a"),
            (Garden::HotTub, "prefab_am_garden_hottub_01a"),
        ];
        // How many are built, told of, and stand once the garage is gone.
        let count = |(garden, model)| {
            let (mut built, mut told, mut helped) = (0, 0, 0);
            for (seed, mut layouts) in generated() {
                for l in &mut layouts {
                    l.choice.garden = Some(garden);
                }
                let mut d = Draft::default();
                d.current = layouts[0].clone();
                let mut house = shown(&layouts);
                if house.refused.is_some() {
                    continue;
                }
                // A bathroom can have the same tub.
                let outside = |p: &Part| {
                    let house = layouts[0].house;
                    p.prop.model == mm3(model) && p.prop.at[1] > house.max[1]
                };
                let stands = house.parts.iter().any(outside);
                let text = words(&d, &house);
                let promise = garden_words(Some(garden)).1;
                assert_eq!(text == promise, stands, "seed {seed} {garden:?}: {text}");
                if stands {
                    built += 1;
                    house.missing.push(Missing::Garden { full: true });
                } else {
                    told += 1;
                    if layouts[0].garage.bays > 0 {
                        let open: Vec<_> = layouts.iter().map(|l| l.with_bays(0)).collect();
                        let open = shown(&open);
                        assert!(open.parts.iter().any(outside), "seed {seed} {garden:?}");
                        helped += 1;
                    }
                }
                let text = words(&d, &house);
                let name = garden_words(Some(garden)).0.to_lowercase();
                let start = format!("No room for the {name}. ");
                assert!(text.starts_with(&start), "{text}");
                // The panel breaks it between two words, into two lines.
                let first = text[..=LINE].rfind(' ').unwrap();
                assert!(text.len() - first <= LINE + 1, "{text}");
                // The two lines leave no space for the note.
                let rest = Some(("The rest.".into(), true));
                assert_eq!(with_note(text.clone(), rest), (text, true));
            }
            (garden, built, told, helped)
        };
        let all = std::thread::scope(|s| {
            let each = pieces.map(|piece| s.spawn(move || count(piece)));
            each.map(|t| t.join().unwrap())
        });
        println!("garden, built, told, helped: {all:?}");
        assert!(all.iter().all(|n| n.1 > 50));
    }

    #[test]
    fn a_saved_pitched_roof_stays_and_is_spoken_of_once() {
        use super::super::super::mansiontrial::shown;
        use super::super::save;
        for roof in [Roof::Gable { rise_m: 4 }, Roof::Hip { rise_m: 1 }] {
            let mut d = Draft::default();
            d.current.roof = roof;
            let flat = shown(std::slice::from_ref(&Draft::default().current));
            assert_eq!(shown(std::slice::from_ref(&d.current)), flat);
            d.add_floor().unwrap();
            let d = save::read(&save::lines(&d)).unwrap();
            assert!(d.layouts().all(|l| l.roof == roof));
            let mut told = [false; 3];
            let mut s = Session::open([0; 2], 1);
            s.tell_roof(&d, &mut told);
            assert_eq!(s.notice, Some(FLAT_ROOF));
            // It lies still until the player does something.
            s.select(&d, Input::default());
            assert!(s.notice.is_some());
            let down = Input {
                department: 1,
                ..Input::default()
            };
            s.select(&d, down);
            assert_eq!(s.notice, None);
            s.tell_roof(&d, &mut told);
            let mut later = Session::open([0; 2], 1);
            later.tell_roof(&d, &mut told);
            assert_eq!((s.notice, later.notice), (None, None));
            // A new drawing does not take the roof over.
            let mut next = d.clone();
            next.change(Field::Layout, 1).unwrap();
            assert_eq!(next.current.roof, Roof::Flat);
            later.tell_roof(&next, &mut told);
            assert_eq!(later.notice, None);
        }
    }

    #[test]
    fn a_floor_is_offered_only_where_the_builder_has_room_for_it() {
        assert!(PARKED.starts_with(HIGHEST));
        let whys = last_floors(false);
        for why in [HIGHEST, PARKED, NO_STAIRS] {
            assert!(whys.contains(&why), "{why} {whys:?}");
        }
        // With a model for each floor none of them is too large.
        let whys = last_floors(true);
        assert!(whys.iter().all(|w| [NO_STAIRS, NOT_SOLD].contains(w)));
        assert_eq!(whys.iter().filter(|w| **w == NO_STAIRS).count(), 1);
    }

    /// Why some houses, of `models` or of single parts, get no further floor.
    fn last_floors(models: bool) -> Vec<&'static str> {
        use super::super::super::mansiontrial::shown_as;
        let shown = |layouts: &[Layout]| shown_as(layouts, None, models);
        let mut whys = Vec::new();
        // Of single parts: the largest with stone between its windows has 150 left
        // on one floor and 63 on two, so a floor takes 87. With glass from wall
        // to wall and its garage it has 137 and 59, so a floor takes 78, and
        // without the garage 164, 89 and 17.
        let houses = [
            ([28, 18], 3, Windows::Auto),
            ([36, 24], 0, Windows::Some),
            ([36, 24], 3, Windows::Auto),
            ([8, 14], 0, Windows::Auto),
            ([8, 11], 0, Windows::Auto),
            ([6, 6], 0, Windows::Auto),
        ];
        for ([w, depth], bays, windows) in houses {
            let mut d = Draft::default();
            let mut garage = d.current.garage;
            garage.bays = bays.max(2);
            d.current = Layout::blank(w, depth, garage).with_bays(bays);
            d.current.windows = [windows; 4];
            assert_eq!(d.next_floor(None), Err(BUILDING));
            let mut built = 0;
            let why = loop {
                let house = shown(&d.layouts().cloned().collect::<Vec<_>>());
                assert_eq!(house.refused, None, "{w} x {depth} m");
                built += 1;
                assert_eq!(d.floors(), built);
                let (_, text) = d.describe(Field::Floor, 0, Some(&house));
                assert!(text.lines().all(|l| l.chars().count() <= LINE));
                match d.next_floor(Some(&house)) {
                    Ok(price) => assert!(text.contains(&money(price))),
                    Err(why) => {
                        assert_eq!(text, why);
                        break why;
                    }
                }
                d.add_floor().unwrap();
            };
            // A saved drawing with this floor still loads, but does not go up.
            d.add_floor().unwrap();
            assert!(d.validate_levels().is_ok());
            let house = shown(&d.layouts().cloned().collect::<Vec<_>>());
            let (text, ok) = note(&d, &house, None).unwrap();
            let floor = built + 1;
            let refused = |advice| format!("Floor {floor} cannot be built. {advice}");
            let smaller = refused("Remove it or make the house smaller.");
            let sold = format!("{NOT_SOLD} Remove the top floor.");
            match why {
                HIGHEST | PARKED => assert_eq!(text, smaller),
                NO_STAIRS => assert_eq!(text, refused("Make the house larger for the stairs.")),
                _ => assert_eq!(
                    text,
                    if house.refused.is_some() {
                        smaller
                    } else {
                        sold
                    }
                ),
            }
            assert_eq!(why == NOT_SOLD, built == SOLD_FLOORS, "{why}");
            assert!(!ok && text.chars().count() <= 2 * LINE);
            println!("{w} x {depth} m, {bays} bays, {windows:?}: {built} floors, then: {why}");
            // From where one stands at the foot of the stairs to where one
            // stands at their head it is 6.3 m.
            assert_eq!(why == NO_STAIRS, w.max(depth) == 6);
            whys.push(why);
        }
        whys
    }

    /// The desk says it on the row, before anybody draws on such a floor, and
    /// does not wait for the house. A drawing of before loads and says it too.
    #[test]
    fn a_floor_which_is_not_sold_is_not_offered() {
        use super::super::super::mansiontrial::shown;
        assert!(NOT_SOLD.contains(&format!(" {SOLD_FLOORS} floors ")));
        assert!(SOLD_FLOORS < MAX_FLOORS && NOT_SOLD.chars().count() <= LINE);
        let mut d = Draft::default();
        let house = shown(std::slice::from_ref(&d.current));
        assert_eq!(note(&d, &house, None), None);
        for floors in 1..=MAX_FLOORS {
            assert_eq!(d.floors(), floors);
            let sold = floors <= SOLD_FLOORS;
            let next = d.next_floor(Some(&house));
            assert_eq!(next.err(), (floors >= SOLD_FLOORS).then_some(NOT_SOLD));
            if floors >= SOLD_FLOORS {
                assert_eq!(d.next_floor(None), Err(NOT_SOLD));
                assert_eq!(d.describe(Field::Floor, 0, None).1, NOT_SOLD);
            }
            // The words of a house which would go up.
            let said = note(&d, &house, None);
            assert_eq!(said.is_none(), sold, "{floors}");
            assert!(said.is_none_or(|s| !s.1 && s.0.chars().count() <= 2 * LINE));
            if floors < MAX_FLOORS {
                d.add_floor().unwrap();
            }
        }
    }

    #[test]
    fn a_house_style_holds_on_every_floor_and_a_new_drawing_starts_with_it() {
        let mut d = Draft::default();
        d.add_floor().unwrap();
        d.add_floor().unwrap();
        let auto = d.clone();
        let mut seen = Vec::new();
        for _ in STYLES {
            d.change(Field::Style, 1).unwrap();
            assert!(d.layouts().all(|l| l.choice == d.current.choice));
            assert!(d.validate_levels().is_ok());
            seen.push(d.describe(Field::Style, 0, None));
        }
        assert_eq!(d, auto);
        let names: Vec<_> = seen.iter().map(|s| s.0.as_str()).collect();
        assert_eq!(
            names,
            [
                "Style: Light marble",
                "Style: Dark club",
                "Style: Classic",
                "Style: Warm modern"
            ]
        );
        d.change(Field::Style, -1).unwrap();
        d.current.windows[1] = super::super::super::mansionplan::edit::Windows::Most;
        // Windows belong to their own floor.
        let below = d.clone();
        d.add_floor().unwrap();
        assert_eq!(
            d.current.windows,
            Layout::blank(8, 8, d.current.garage).windows
        );
        assert_eq!(d.current.choice, below.current.choice);
        d.remove_top();
        assert_eq!(d, below);
        d.change(Field::Layout, 1).unwrap();
        assert_eq!(d.current.choice, below.current.choice);
        assert!(d.current.windows.iter().all(|w| *w == Default::default()));
    }

    #[test]
    fn every_choice_can_be_undone_redone_saved_and_loaded() {
        use super::super::super::mansionplan::edit::{
            Edge, Feature, Furniture, Garden, Material, Mood, Windows,
        };
        use super::super::save;
        type Set = fn(&mut Layout);
        let sets: &[Set] = &[
            |l| l.windows[0] = Windows::None,
            |l| l.windows[1] = Windows::Some,
            |l| l.windows[2] = Windows::Most,
            |l| l.windows[3] = Windows::None,
            |l| l.rooms[0].choice.style = Some(Style::WarmModern),
            |l| l.rooms[1].choice.style = Some(Style::DarkClub),
            |l| l.rooms[0].choice.furniture = Furniture::Small,
            |l| l.rooms[1].choice.furniture = Furniture::None,
            |l| l.rooms[0].choice.feature = Feature::On(Edge::Rear),
            |l| l.rooms[1].choice.feature = Feature::Off,
            |l| l.rooms[0].choice.floor = Some(Material::Stone),
            |l| l.choice.floor = Some(Material::Stone),
            |l| l.choice.light = Some(Mood::Bright),
            |l| l.choice.garden = Some(Garden::Fountain),
        ];
        let mut d = Draft::default();
        d.current = drawing().1;
        let mut s = Session::open([0; 2], 1);
        let mut steps = vec![d.clone()];
        let keep = |s: &mut Session, d: &mut Draft, next: Draft, steps: &mut Vec<Draft>| {
            assert_ne!(*d, next);
            s.record(Revision::Edit, std::mem::replace(d, next));
            assert_eq!(save::read(&save::lines(d)).as_ref(), Some(&*d));
            steps.push(d.clone());
        };
        for _ in 1..STYLES.len() {
            let mut next = d.clone();
            next.change(Field::Style, 1).unwrap();
            keep(&mut s, &mut d, next, &mut steps);
        }
        for set in sets {
            let mut next = d.clone();
            set(&mut next.current);
            keep(&mut s, &mut d, next, &mut steps);
        }
        for i in (0..steps.len() - 1).rev() {
            let next = s.target(Revision::Undo).unwrap().clone();
            s.record(Revision::Undo, std::mem::replace(&mut d, next));
            assert_eq!(d, steps[i]);
        }
        assert!(save::lines(&d)[0].starts_with("pm_architect 1 "));
        for want in &steps[1..] {
            let next = s.target(Revision::Redo).unwrap().clone();
            s.record(Revision::Redo, std::mem::replace(&mut d, next));
            assert_eq!(&d, want);
        }
        assert!(save::lines(&d)[0].starts_with("pm_architect 3 "));
    }

    #[test]
    fn history_retraces_complete_drawings_until_a_new_edit() {
        use Revision::*;
        let mut s = Session::open([0; 2], 1);
        let blank = Draft::default();
        let mut drawn = blank.clone();
        drawn.current = drawing().1;
        let mut guest = drawn.clone();
        guest.change(Field::Layout, 1).unwrap();
        s.record(Edit, blank.clone());
        s.record(Edit, drawn.clone());
        assert_eq!(s.target(Undo), Some(&drawn));
        s.record(Undo, guest.clone());
        s.record(Undo, drawn.clone());
        assert!(s.target(Undo).is_none());
        assert_eq!(s.target(Redo), Some(&drawn));
        s.record(Redo, blank.clone());
        assert_eq!(s.target(Redo), Some(&guest));
        assert_eq!(s.target(Undo), Some(&blank));
        s.record(Edit, drawn.clone());
        assert_eq!(s.target(Undo), Some(&drawn));
        assert!(s.target(Redo).is_none());
        assert!(Session::open([0; 2], 1).target(Undo).is_none());
    }

    #[test]
    fn room_focus_expires_on_drawing_roof_history_and_floor_changes() {
        let mut d = Draft::default();
        d.change(Field::Layout, 1).unwrap();
        let mut session = Session::open([1, 2], 3);
        session.cursor = FIELDS.len();
        assert_eq!(session.focused_room(&d), None);
        for key in [
            Input {
                accept: true,
                ..Input::default()
            },
            Input {
                catalog: true,
                ..Input::default()
            },
            Input {
                store: true,
                ..Input::default()
            },
            Input {
                reset: true,
                ..Input::default()
            },
        ] {
            session.close_up = true;
            assert_eq!(session.focused_room(&d), Some(0));
            session.select(&d, key);
            assert_eq!(session.focused_room(&d), None);
        }
        session.close_up = true;
        session.drawing = Some(Drawing::new(&d.current));
        assert_eq!(session.focused_room(&d), None);
        session.drawing = None;
        session.confirm = Some(Field::Floor);
        assert_eq!(session.focused_room(&d), None);
        session.confirm = None;
        session.select(&Draft::default(), Input::default());
        assert!(!session.close_up);
    }

    #[test]
    fn browsing_levels_saves_the_view_without_spending_changes_or_losing_redo() {
        use Revision::*;
        let mut s = Session::open([0; 2], 1);
        let mut d = Draft::default();
        let ground = d.clone();
        d.add_floor().unwrap();
        s.record(Edit, ground.clone());
        let blank = d.clone();
        d.current.rooms.push(drawing().1.rooms[0]);
        s.record(Edit, blank.clone());
        let furnished = d.clone();
        d = s.target(Undo).unwrap().clone();
        s.record(Undo, furnished.clone());
        for _ in 0..25 {
            let prev = d.clone();
            d.change(Field::Floor, 1).unwrap();
            s.record(Browse, prev);
        }
        assert_eq!(d.level(), 0);
        assert_eq!(s.history.len(), 1);
        assert_eq!(s.target(Undo), Some(&ground));
        assert_eq!(s.target(Redo), Some(&furnished));
        assert_eq!(
            super::super::save::read(&super::super::save::lines(&d)),
            Some(d.clone())
        );
        s.record(Redo, d.clone());
        assert_eq!(s.target(Undo), Some(&d));
    }

    #[test]
    fn redo_shares_the_24_change_budget() {
        use Revision::*;
        let mut s = Session::open([0; 2], 1);
        for _ in 0..30 {
            s.record(Edit, Draft::default());
        }
        for _ in 0..24 {
            assert!(s.target(Undo).is_some());
            s.record(Undo, Draft::default());
        }
        assert!(s.target(Undo).is_none());
        for _ in 0..24 {
            assert!(s.target(Redo).is_some());
            s.record(Redo, Draft::default());
        }
        assert!(s.target(Redo).is_none());
        assert_eq!(s.history.len(), 24);
    }

    fn drawing() -> (Drawing, Layout, Plan) {
        use super::super::super::mansionplan::edit::Edge;
        let mut l = Draft::default().current;
        let rooms = Layout::from_design(&Design::default()).unwrap().rooms;
        l.rooms.extend_from_slice(&rooms[..2]);
        l.rooms[0].room.floor = Rect::between([-10., 2.], [-6., 6.]);
        l.rooms[0].room.spec.door = RoomDoor::Single;
        l.rooms[0].door_edge = Edge::Right;
        l.rooms[1].room.floor = Rect::between([2., 2.], [6., 6.]);
        l.rooms[1].door_edge = Edge::Left;
        let plan = l.plan().unwrap();
        (Drawing::new(&l), l, plan)
    }

    fn pad(select: i32, department: i32) -> Input {
        Input {
            select,
            department,
            ..Input::default()
        }
    }

    #[test]
    fn the_new_doorway_uses_the_access_checked_model_and_disappears_on_edit() {
        use super::super::{Preview, Site, draw::Action};
        let site = Site {
            floor: [0.; 3],
            yaw: 160.,
        };
        let mut draft = Draft::default();
        let key = |select, department| Input {
            accept: true,
            ..pad(select, department)
        };
        let mut first = Drawing::new(&draft.current);
        first.input(&draft.current, key(3, 0));
        let Action::Apply(next) = first.input(&draft.current, key(4, -6)) else {
            panic!("first room");
        };
        draft.current = next;
        let layout = &draft.current;
        let plan = layout.plan().unwrap();
        let mut draw = Drawing::new(layout);
        let hud = |d: &Drawing| floorplan(d, layout, &plan, d.hint(layout, false).3);
        let original = hud(&draw);
        // The right-hand gap is too narrow for the route. The settled
        // proposal must move the marker to the rear wall before Apply.
        draw.input(layout, key(-4, 0));
        draw.input(layout, pad(6, -6));
        let mut view = Preview::default();
        view.update(site, &draft, &plan, Some(&mut draw), 0);
        assert_eq!(hud(&draw).doors, original.doors);
        view.update(site, &draft, &plan, Some(&mut draw), 350);
        let shown = hud(&draw);
        assert_eq!(shown.rooms, original.rooms);
        assert_eq!(shown.doors.len(), original.doors.len() + 1);
        assert_eq!(shown.doors.last(), Some(&[-9., 10.]));
        let mut copy = draw.clone();
        let Action::Apply(accepted) = copy.input(layout, key(0, 0)) else {
            panic!("Apply preview");
        };
        let built = floorplan(&copy, &accepted, &accepted.plan().unwrap(), true);
        assert_eq!(built.doors.len(), shown.doors.len());
        assert!(built.doors.iter().all(|p| shown.doors.contains(p)));
        draw.input(layout, pad(1, 0));
        assert_eq!(hud(&draw).doors, original.doors);
        draw.input(
            layout,
            Input {
                back: true,
                ..Default::default()
            },
        );
        assert_eq!(hud(&draw).doors, original.doors);
        assert_eq!(layout.rooms.len(), 1);
    }

    #[test]
    fn desk_and_drawing_adjust_a_saved_door_offset_and_undo_together() {
        use super::super::{draw::Action, save};
        use Revision::*;

        let mut current = drawing().1;
        current.rooms[0].offset_m = 1.;
        let single = Draft {
            current,
            ..Draft::default()
        };
        let restored = save::read(&save::lines(&single)).unwrap();
        assert_eq!(restored, single);
        for (delta, door, offset) in [(1, RoomDoor::Double, 0.5), (-1, RoomDoor::Open, 0.)] {
            let mut edited = restored.clone();
            edited.change(Field::Opening(0), delta).unwrap();
            let p = edited.current.rooms[0];
            assert_eq!((p.room.spec.door, p.offset_m), (door, offset));
            assert_eq!(save::read(&save::lines(&edited)), Some(edited.clone()));

            let mut draw = Drawing::new(&restored.current);
            let accept = Input {
                accept: true,
                ..Input::default()
            };
            draw.input(&restored.current, accept);
            draw.input(&restored.current, pad(delta, 5)); // Move to Opening
            assert_eq!(
                draw.input(&restored.current, accept),
                Action::Apply(edited.current.clone())
            );

            let mut session = Session::open([0; 2], 1);
            session.record(Edit, restored.clone());
            assert_eq!(session.target(Undo), Some(&single));
            session.record(Undo, edited.clone());
            assert_eq!(session.target(Redo), Some(&edited));
        }
    }

    #[test]
    fn copy_keeps_the_source_and_adds_one_label_and_one_door_until_cancelled() {
        let (mut draw, layout, plan) = drawing();
        let snapshot = |d: &Drawing| floorplan(d, &layout, &plan, true);
        let original = snapshot(&draw);
        draw.input(
            &layout,
            Input {
                accept: true,
                ..Input::default()
            },
        );
        draw.input(
            &layout,
            Input {
                catalog: true,
                ..Input::default()
            },
        );
        let proposed = snapshot(&draw);
        assert!(proposed.rooms.starts_with(&original.rooms));
        assert_eq!(proposed.rooms.len(), original.rooms.len() + 1);
        assert_eq!(proposed.active, Some([-6., 2., -2., 6.]));
        assert_eq!(proposed.labels.last(), original.labels.first());
        assert!(proposed.doors.starts_with(&original.doors));
        assert_eq!(proposed.doors.len(), original.doors.len() + 1);
        assert_eq!(proposed.doors.last(), Some(&[-2., 4.]));
        draw.input(
            &layout,
            Input {
                back: true,
                ..Input::default()
            },
        );
        assert_eq!(snapshot(&draw), original);
    }

    #[test]
    fn preview_tracks_room_labels_and_door_edits_until_cancel() {
        let (mut draw, layout, plan) = drawing();
        let original = floorplan(&draw, &layout, &plan, true);
        let door = original.doors.iter().position(|p| *p == [-6., 4.]).unwrap();
        let mut expected = original.clone();
        draw.input(
            &layout,
            Input {
                accept: true,
                ..Input::default()
            },
        );
        draw.input(&layout, pad(1, 2));
        draw.input(&layout, pad(1, 1));
        expected.labels[0] = ("Dining", "Marble");
        assert_eq!(floorplan(&draw, &layout, &plan, true), expected);

        // Right to rear wall, then shift the marker 1 m to the right.
        draw.input(&layout, pad(1, 1));
        expected.doors[door] = [-8., 6.];
        assert_eq!(floorplan(&draw, &layout, &plan, true), expected);
        draw.input(&layout, pad(2, 2));
        expected.doors[door] = [-7., 6.];
        assert_eq!(floorplan(&draw, &layout, &plan, true), expected);

        // A wider opening on the same wall progressively reduces the offset.
        draw.input(&layout, pad(1, -1));
        expected.doors[door] = [-7.5, 6.];
        expected.door_widths[door] = 2.5;
        assert_eq!(floorplan(&draw, &layout, &plan, true), expected);
        draw.input(&layout, pad(1, 0));
        expected.doors[door] = [-8., 6.];
        expected.door_widths[door] = 3.;
        assert_eq!(floorplan(&draw, &layout, &plan, true), expected);
        draw.input(
            &layout,
            Input {
                back: true,
                ..Input::default()
            },
        );
        assert_eq!(floorplan(&draw, &layout, &plan, true), original);
    }

    #[test]
    fn overlay_shows_blocked_moves_and_resizes_before_confirmation() {
        let (mut draw, layout, plan) = drawing();
        let snapshot = |d: &Drawing| floorplan(d, &layout, &plan, d.hint(&layout, false).3);
        let original = snapshot(&draw);
        for tool in [0, 1] {
            draw.input(
                &layout,
                Input {
                    accept: true,
                    ..Input::default()
                },
            );
            draw.input(
                &layout,
                Input {
                    accept: true,
                    ..pad(0, tool)
                },
            );
            // The right edge first crosses the second room at x = 2.
            draw.input(&layout, pad(9, 0));
            assert!(snapshot(&draw).invalid);
            draw.input(&layout, pad(-3, 0));
            assert!(!snapshot(&draw).invalid);
            draw.input(&layout, pad(3, 0));
            assert!(snapshot(&draw).invalid);
            draw.input(
                &layout,
                Input {
                    back: true,
                    ..Input::default()
                },
            );
            assert_eq!(snapshot(&draw), original);
        }
    }

    #[test]
    fn moving_or_resizing_replaces_the_old_outline_and_door_until_cancel() {
        let (mut draw, layout, plan) = drawing();
        let original = floorplan(&draw, &layout, &plan, true);
        let door = original.doors.iter().position(|p| *p == [-6., 4.]).unwrap();
        for (tool, movement, bounds, marker) in [
            (0, pad(1, -2), [-9., 4., -5., 8.], [-5., 6.]),
            (1, pad(2, -2), [-10., 2., -4., 8.], [-4., 5.]),
        ] {
            draw.input(
                &layout,
                Input {
                    accept: true,
                    ..Input::default()
                },
            );
            draw.input(
                &layout,
                Input {
                    accept: true,
                    ..pad(0, tool)
                },
            );
            draw.input(&layout, movement);
            let mut expected = original.clone();
            expected.active = Some(bounds);
            expected.rooms[0] = bounds;
            expected.doors[door] = marker;
            expected.cursor = draw.cursor();
            assert_eq!(floorplan(&draw, &layout, &plan, true), expected);
            draw.input(
                &layout,
                Input {
                    back: true,
                    ..Input::default()
                },
            );
            assert_eq!(floorplan(&draw, &layout, &plan, true), original);
        }
    }

    #[test]
    fn garage_on_another_plan_cannot_lock_out_a_custom_room() {
        use super::super::super::mansionplan::edit::Edge;
        let mut d = Draft::default();
        let mut room = Layout::from_design(&Design::default()).unwrap().rooms[0];
        room.room.floor = Rect::between([-14., 4.], [-8., 9.]);
        room.room.spec.door = RoomDoor::Single;
        room.door_edge = Edge::Right;
        d.current.rooms.push(room);
        let original = d.current.clone();
        assert!(original.plan().is_ok());
        d.change(Field::Layout, 1).unwrap();
        for field in [Field::Side, Field::Door, Field::Bays] {
            d.change(field, 1).unwrap();
        }
        let guest = d.current.clone();
        assert!(guest.plan().is_ok());
        assert_eq!(guest.garage.side, Side::Left);
        let mut blocked = original.clone();
        blocked.garage = guest.garage;
        assert!(blocked.plan().is_err());

        d.change(Field::Layout, -1).unwrap();
        assert_eq!(d.current, original);
        assert!(d.current.plan().is_ok());
        d.change(Field::Layout, 1).unwrap();
        assert_eq!(d.current, guest);
    }

    #[test]
    fn blank_drawing_and_both_starters_keep_their_changes() {
        let mut d = Draft::default();
        assert_eq!(d.rooms(), 0);
        d.change(Field::Depth, 1).unwrap();
        d.change(Field::Layout, 1).unwrap();
        assert_eq!(d.rooms(), 10);
        d.change(Field::Room(0), 1).unwrap();
        let guest = d.current.rooms.clone();
        d.change(Field::Layout, 1).unwrap();
        assert_eq!(d.rooms(), 8);
        d.change(Field::Room(0), 1).unwrap();
        d.change(Field::Bays, 1).unwrap();
        d.change(Field::Layout, 1).unwrap();
        assert_eq!(d.rooms(), 0);
        assert_eq!(d.current.house.max[1], 19.);
        d.change(Field::Layout, -1).unwrap();
        assert_eq!(d.current.rooms[0].room.spec.kind, RoomKind::Dining);
        assert_eq!(d.current.garage.bays, 4);
        d.change(Field::Layout, -1).unwrap();
        assert_eq!(d.current.rooms, guest);
    }
    #[test]
    fn all_desks_have_draw_and_editable_walls() {
        let mut d = Draft::default();
        for _ in 0..3 {
            for i in 0..d.count() {
                let f = d.field(i);
                let old = d.current.clone();
                d.change(f, 1).unwrap();
                if !matches!(f, Field::View | Field::Floor | Field::RemoveFloor) {
                    assert_ne!(old, d.current);
                }
                d.change(f, -1).unwrap();
                assert_eq!(old, d.current);
                assert!(d.current.plan().is_ok());
                assert!(!d.describe(f, 0, None).0.is_empty());
            }
            d.change(Field::Layout, 1).unwrap();
        }
    }
}
