//! What one house may spend, and the optional parts it goes without. Every
//! builder asks here before it adds a group.
use super::super::mansionplan::{Plan, RoomKind, reef};
use super::{MAX_CLOSED, MAX_PIECES, available, interior, rooms::Rooms};
use std::sync::Arc;

/// One group which goes in whole or not at all.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Want {
    /// Steps on the oak flight from this floor up, which is a slope of marble
    /// without them. The other kind always has steps. It gets walnut over its
    /// steel sides.
    Treads(usize),
    /// The furniture of a room, by floor and index.
    Room(usize, usize),
    /// The main lamp of a room, or a chandelier where no furniture stands.
    Lamp(usize, usize),
    /// A larger set for that room, from 1.
    Step(usize, usize, usize),
    /// The floor of its style over the one of the house.
    Floor(usize, usize),
    /// A larger aquarium than the table tank in that room.
    Tank(usize, usize, reef::Size),
    Oak(usize, usize),
    Hall(Group),
    /// Furniture of a hall in a styled house, by floor and its place in the
    /// list of `Rooms`.
    Salon(usize, usize),
    Bowls,
    Sideboards,
    Lounge,
    Tapestry,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Group {
    Console,
    Rug,
    Seats,
    /// Two plants beside the front door.
    Plants,
    /// Low hedges along the street and sunbeds towards the garden.
    Terrace,
}

impl Want {
    pub fn level(self) -> usize {
        match self {
            Self::Treads(level)
            | Self::Room(level, _)
            | Self::Lamp(level, _)
            | Self::Step(level, ..)
            | Self::Floor(level, _)
            | Self::Tank(level, ..)
            | Self::Oak(level, _)
            | Self::Salon(level, _) => level,
            _ => 0,
        }
    }
}

/// Every optional group of these floors with this many flights of stairs, the
/// most important first. The finished shell is no option. The first flight is
/// in sight of the front door, so its steps come first. The smallest set of
/// every room comes before any upgrade.
pub(super) fn order(plans: &[Plan], flights: usize) -> Vec<Want> {
    use Want::*;
    let rooms = || {
        plans
            .iter()
            .enumerate()
            .flat_map(|(level, p)| p.rooms.iter().enumerate().map(move |(i, r)| (level, i, r)))
    };
    let of = |kinds: &'static [RoomKind]| rooms().filter(|(.., r)| kinds.contains(&r.spec.kind));
    let steps = |levels: std::ops::Range<usize>| levels.map(Treads);
    let mut out: Vec<_> = steps(0..flights.min(1)).collect();
    out.extend(rooms().map(|(level, i, _)| Room(level, i)));
    out.extend(steps(1..flights));
    // One step for every aquarium before the next step of any.
    for size in [reef::Size::One, reef::Size::Full] {
        out.extend(of(&[RoomKind::Aquarium]).map(|(level, i, _)| Tank(level, i, size)));
    }
    out.extend(of(&[RoomKind::Bedroom]).map(|(level, i, _)| Oak(level, i)));
    out.extend(
        [
            Group::Console,
            Group::Rug,
            Group::Plants,
            Group::Terrace,
            Group::Seats,
        ]
        .map(Hall),
    );
    // The lounge is laid on the dressed table.
    out.extend([Bowls, Sideboards, Lounge, Tapestry]);
    out
}

#[derive(Clone, Debug)]
pub(super) struct Terms {
    pub most: usize,
    /// The last pass may go up to here.
    pub closed: usize,
    without: Vec<Want>,
    /// The styled furniture. None keeps the sets of the surveys.
    pub rooms: Option<Arc<Rooms>>,
}

impl Default for Terms {
    /// Everything which fits, first come, first served.
    fn default() -> Self {
        Self {
            most: MAX_PIECES,
            closed: MAX_CLOSED,
            without: Vec::new(),
            rooms: None,
        }
    }
}

impl Terms {
    /// No limit of its own. The caller counts the finished house.
    pub fn counted(without: Vec<Want>, rooms: Option<Arc<Rooms>>) -> Self {
        const OPEN: usize = 100_000;
        Self {
            most: OPEN,
            closed: OPEN,
            without,
            rooms,
        }
    }

    pub fn takes(&self, want: Want) -> bool {
        !self.without.contains(&want) && !(self.rooms.is_some() && interior::replaced(want))
    }

    pub fn tank(&self, level: usize, room: usize) -> reef::Size {
        [reef::Size::Full, reef::Size::One]
            .into_iter()
            .find(|&size| self.takes(Want::Tank(level, room, size)))
            .unwrap_or(reef::Size::Table)
    }

    pub fn fits(&self, pool: Option<(i32, u32)>, n: usize) -> bool {
        n <= self.most && available(pool, n)
    }

    pub fn fits_closed(&self, pool: Option<(i32, u32)>, n: usize) -> bool {
        n <= self.closed && available(pool, n)
    }
}
