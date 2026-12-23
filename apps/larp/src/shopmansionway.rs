//! The stairs of a drawing for the design desk and its board. Those of a
//! house come from its own flights, so nothing else has to guess where they
//! go. Before there is a house the same solver answers.
use super::super::mansionplan::{
    Entrance, Plan, Rect, RoomId, RoomKind, Side,
    flight::Issue,
    shaft::{self, Shaft},
};
use super::house::{self, Choices, House};
use super::{budget::Want, climb, well};

/// One flight in the metres of the drawing, also in a house which is built
/// mirrored.
#[derive(Clone, PartialEq, Debug)]
pub(in super::super) struct Way {
    /// The floor at its foot, from zero.
    pub level: usize,
    /// The side of the house it stands on.
    pub side: Side,
    /// One metre in the direction somebody walks up.
    pub up: [f32; 2],
    /// What it takes of the lower floor with its guards.
    pub ground: Rect,
    /// The hole in the floor above.
    pub opening: Rect,
    /// Its treads from the lowest. Empty if it is a slope.
    pub steps: Vec<Rect>,
}

impl House {
    /// Every flight, from the ground floor up.
    pub fn ways(&self) -> Vec<Way> {
        let climb = &self.shell.climb;
        let ways = climb.shafts.iter().enumerate().map(|(level, &s)| {
            let stepped = self.shell.terms.takes(Want::Treads(level));
            let way = Way::new(level, s, climb::noses(s.make, stepped));
            if self.stand.mirrored {
                way.mirrored()
            } else {
                way
            }
        });
        ways.collect()
    }
}

/// What the stairs take of one floor with their guards, as drawn.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub(in super::super) struct Ends {
    /// The foot of the flight to the floor above.
    pub up: Option<Rect>,
    /// The opening of the one from below.
    pub down: Option<Rect>,
}

/// A drawing without a place for its stairs.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(in super::super) struct Blocked {
    /// The floor to change, from zero.
    pub level: usize,
    pub issue: Issue,
    /// Of the room in the way, or the one whose door is.
    pub kind: Option<RoomKind>,
    /// What the flight would take of that floor where it goes first. None if
    /// the issue has no place.
    pub place: Option<Rect>,
}

/// Where the stairs of a drawing go, for every floor. A house can still move a
/// flight to need fewer objects, or be refused for their number.
pub(super) fn ends(plans: &[Plan], choices: Choices) -> Result<Vec<Ends>, Blocked> {
    // The walls of a drawing which cannot be turned over are the fault then.
    let Ok((built, choices, mirrored)) = house::built(plans, choices) else {
        return Ok(vec![Ends::default(); plans.len()]);
    };
    let drawn = |r: Rect| if mirrored { reflected(r) } else { r };
    let shafts = shaft::find(&built, choices.stair, choices.make).map_err(|e| Blocked {
        level: e.level,
        issue: e.issue,
        kind: room_of(e.issue).and_then(|id| {
            let mut rooms = built[e.level].rooms.iter();
            Some(rooms.find(|r| r.id == id)?.spec.kind)
        }),
        place: e.place(&built, choices.stair, choices.make).map(drawn),
    })?;
    let end = |level: usize, up| {
        let s = shafts.get(level)?;
        Some(drawn(s.end(up).barrier))
    };
    let floors = 0..plans.len();
    let floors = floors.map(|level| Ends {
        up: end(level, true),
        down: level.checked_sub(1).and_then(|below| end(below, false)),
    });
    Ok(floors.collect())
}

/// The same for the desk, which has not resolved the house yet. `side` is the
/// one the player chose.
pub(in super::super) fn stairs(plans: &[Plan], side: Option<Side>) -> Result<Vec<Ends>, Blocked> {
    let stair = side.into();
    ends(
        plans,
        Choices {
            stair,
            ..Choices::default()
        },
    )
}

/// Why no flight goes up in this drawing. A house can still be refused for
/// the number of its objects.
pub(super) fn refused(plans: &[Plan], choices: Choices) -> Option<Blocked> {
    ends(plans, choices).err()
}

fn room_of(issue: Issue) -> Option<RoomId> {
    match issue {
        Issue::Room(id) | Issue::Door(Entrance::Room(id)) => Some(id),
        _ => None,
    }
}

impl Blocked {
    /// The room in the way, or the one whose door is.
    pub fn room(&self) -> Option<RoomId> {
        room_of(self.issue)
    }

    /// What the player can do about it.
    pub fn advice(&self) -> String {
        // The names which the desk has for them.
        let kind = match self.kind {
            Some(RoomKind::Cinema) => "theater".into(),
            Some(RoomKind::Living) => "living room".into(),
            Some(RoomKind::Dining) => "dining room".into(),
            Some(RoomKind::Dressing) => "dressing room".into(),
            Some(RoomKind::Empty) | None => "room".into(),
            Some(kind) => format!("{kind:?}").to_lowercase(),
        };
        let what = match self.issue {
            Issue::Walls(e) => return e.reason().into(),
            Issue::Room(_) => format!("Move the {kind}"),
            Issue::Door(Entrance::Room(_)) => format!("Move the {kind} door"),
            Issue::Door(Entrance::Front(_)) => "Move the front door".into(),
            Issue::Door(Entrance::Garden) => "Move the garden door".into(),
            Issue::Door(_) => "Move the garage".into(),
            Issue::Space => "Make the house larger".into(),
            Issue::Layout(_) | Issue::Wall => "Leave more open floor".into(),
        };
        what + " for the stairs."
    }
}

fn reflected(r: Rect) -> Rect {
    Rect::between([0. - r.max[0], r.min[1]], [0. - r.min[0], r.max[1]])
}

impl Way {
    /// `noses` from the lowest, each as its distance from the head.
    fn new(level: usize, s: Shaft, noses: Vec<f32>) -> Self {
        let cut = well::cut(s.make);
        let (head, foot) = (s.point(0., 0.), s.point(0., 1.));
        let next = noses.iter().copied().skip(1).chain([0.]);
        Self {
            level,
            side: s.end(true).side,
            up: std::array::from_fn(|i| head[i] - foot[i]),
            ground: s.end(true).barrier,
            opening: s.rect([-cut.half, cut.half], [cut.head, cut.far]),
            steps: noses
                .iter()
                .zip(next)
                .map(|(&a, b)| s.rect([-0.75, 0.75], [b, a]))
                .collect(),
        }
    }

    fn mirrored(self) -> Self {
        Self {
            side: match self.side {
                Side::Left => Side::Right,
                Side::Right => Side::Left,
            },
            up: [0. - self.up[0], self.up[1]],
            ground: reflected(self.ground),
            opening: reflected(self.opening),
            steps: self.steps.into_iter().map(reflected).collect(),
            ..self
        }
    }
}
