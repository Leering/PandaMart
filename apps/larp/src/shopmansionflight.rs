//! Optional office feasibility check. Never part of save decoding, ordinary
//! Layout::plan, or permission to build or walk on a physical deck.
//! Front of house is y=0. An ascent runs toward decreasing Y. Consecutive
//! flights use opposite sides so the incoming void cannot eat the next ramp.
use super::{
    Entrance, Plan, Rect, RoomId, Side,
    edit::{self, LANDING, Layout, LayoutError, WALK_CLEARANCE},
    walls::{self, WallError},
};

// Mirror the measured right-hand flight in shopmansionstair. The editor
// checks the guards, the clear portions of the walk and both approaches.
// Only the physical inspector can verify actual deck support and headroom.
const X: f32 = 1.60;
const HALF: f32 = 0.75;
const GUARD: f32 = 0.24;
const LIP: f32 = 3.35;
const EDGE: f32 = 7.85;
const FOOT: f32 = 9.33689;
const ENTRY: f32 = 10.35;
const EXIT: f32 = 2.15;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct End {
    pub side: Side,
    /// Display the run downstairs and the opening upstairs.
    pub steps: Rect,
    /// Non-walkable rectangle including side guards and the closed end.
    pub barrier: Rect,
    /// Centre of the flat area at the open end.
    pub stop: [f32; 2],
    pub approach: Rect,
}

pub(super) fn end(side: Side, up: bool) -> End {
    let x = side.sign() * X;
    let (near, far, stop, mouth) = if up {
        (LIP - GUARD, LIP + 6., ENTRY, LIP + 6.)
    } else {
        (LIP - 0.001, EDGE + GUARD, EXIT, LIP - 0.001)
    };
    End {
        side,
        steps: Rect::between([x - HALF, LIP], [x + HALF, if up { FOOT } else { EDGE }]),
        barrier: Rect::between([x - HALF - GUARD, near], [x + HALF + GUARD, far]),
        stop: [x, stop],
        approach: Rect::between(
            [x - WALK_CLEARANCE, mouth],
            [
                x + WALK_CLEARANCE,
                stop + if up { WALK_CLEARANCE } else { -WALK_CLEARANCE },
            ],
        ),
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OnFloor {
    pub up: Option<End>,
    pub down: Option<End>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Route {
    pub first: Side,
    pub floors: usize,
}

impl Route {
    /// Zero-based level, independent of the floor currently on the desk.
    pub fn floor(self, level: usize) -> Option<OnFloor> {
        if level >= self.floors {
            return None;
        }
        let other = if self.first == Side::Right {
            Side::Left
        } else {
            Side::Right
        };
        let (up, down) = if level % 2 == 0 {
            (self.first, other)
        } else {
            (other, self.first)
        };
        Some(OnFloor {
            up: (level + 1 < self.floors).then(|| end(up, true)),
            down: (level > 0).then(|| end(down, false)),
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Issue {
    Layout(LayoutError),
    Walls(WallError),
    Space,
    Room(RoomId),
    Door(Entrance),
    Wall,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Conflict {
    /// Zero-based. Add one for a player-facing floor number.
    pub level: usize,
    pub issue: Issue,
}

/// The first conflict for each of the two possible ground floor starts.
/// They can be on different floors, e.g. after switching floors to edit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NoFit {
    pub right: Conflict,
    pub left: Conflict,
}

impl NoFit {
    fn both(level: usize, issue: Issue) -> Self {
        let conflict = Conflict { level, issue };
        Self {
            right: conflict,
            left: conflict,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LevelCheck {
    level: usize,
    floors: usize,
    house: Rect,
    /// Side of the garage, where the first flight goes if both are free.
    garage: Side,
    right: Result<(), Issue>,
    left: Result<(), Issue>,
}

/// Side of the house on which its garage stands.
pub fn garage_side(plan: &Plan) -> Side {
    if plan.garage.floor.center()[0] < plan.house.center()[0] {
        Side::Left
    } else {
        Side::Right
    }
}

pub(super) fn check(
    plan: &Plan,
    panels: &[walls::Panel],
    upstairs: bool,
    ends: OnFloor,
) -> Result<(), Issue> {
    let mut solids: Vec<_> = panels.iter().map(walls::Panel::footprint).collect();
    let mut stops = vec![LANDING.center()];
    for (endpoint, incoming) in [(ends.up, false), (ends.down, true)] {
        let Some(e) = endpoint else { continue };
        let occupied = e.barrier.union(e.approach);
        if !edit::fits(plan.house, occupied) || edit::intersects(e.barrier, LANDING) {
            return Err(Issue::Space);
        }
        // Leave the flat top turn to the common hall free. The foot can
        // be approached from either side through any connected open aisle.
        // Only the two usual places lie beside that hall.
        let usual = e.stop == [e.side.sign() * X, EXIT];
        let turn = (incoming && usual).then(|| {
            Rect::between(
                [e.stop[0].min(0.) - WALK_CLEARANCE, EXIT - WALK_CLEARANCE],
                [e.stop[0].max(0.) + WALK_CLEARANCE, EXIT + WALK_CLEARANCE],
            )
        });
        let conflict = |r: Rect| {
            edit::intersects(e.barrier, r)
                || edit::intersects(e.approach, r)
                || turn.is_some_and(|t| edit::intersects(t, r))
        };
        if let Some(room) = plan.rooms.iter().find(|r| conflict(r.floor)) {
            return Err(Issue::Room(room.id));
        }
        for &door in &plan.doors {
            let area = walls::passage(plan, door).map_err(Issue::Walls)?;
            if edit::intersects(e.barrier, area) {
                return Err(Issue::Door(door.entrance));
            }
        }
        if solids.iter().copied().any(conflict) {
            return Err(Issue::Wall);
        }
        solids.push(e.barrier);
        stops.push(e.stop);
    }
    edit::check_access(
        plan.house,
        &plan.walls,
        &plan.doors,
        &plan.rooms,
        upstairs,
        &solids,
        &stops,
    )
    .map_err(Issue::Layout)
}

/// Pass a validated Layout::plan output. Cache this small result for hidden
/// floors. Only the active result needs replacing for a settled room edit.
pub fn assess(plan: &Plan, level: usize, floors: usize) -> LevelCheck {
    let mut result = LevelCheck {
        level,
        floors,
        house: plan.house,
        garage: garage_side(plan),
        right: Err(Issue::Space),
        left: Err(Issue::Space),
    };
    if level >= floors
        || floors < 2
        || !edit::valid_box(plan.house, 6.)
        || !edit::fits(plan.house, LANDING)
        || plan.rooms.len() > edit::MAX_ROOMS
        || plan
            .rooms
            .iter()
            .any(|r| edit::intersects(r.floor, LANDING))
        || (level == 0)
            != plan
                .doors
                .first()
                .is_some_and(|d| matches!(d.entrance, Entrance::Front(_)))
    {
        return result;
    }
    let panels = match walls::panels(plan) {
        Ok(p) => p,
        Err(e) => {
            result.right = Err(Issue::Walls(e));
            result.left = result.right;
            return result;
        }
    };
    let candidate = |first| {
        let route = Route { first, floors };
        check(
            plan,
            &panels,
            level > 0,
            route.floor(level).ok_or(Issue::Space)?,
        )
    };
    result.right = candidate(Side::Right);
    result.left = candidate(Side::Left);
    result
}

/// Recompute all checks after changing the house envelope, floor count or
/// slot. A stale count or a reordered floor never produces a valid result.
pub fn resolve(checks: &[LevelCheck]) -> Result<Option<Route>, NoFit> {
    if checks.is_empty() || (checks.len() == 1 && checks[0].floors == 1 && checks[0].level == 0) {
        return Ok(None);
    }
    let floors = checks.len();
    let mut right = None;
    let mut left = None;
    for (level, c) in checks.iter().enumerate() {
        if c.floors != floors || c.level != level || c.house != checks[0].house {
            return Err(NoFit::both(level, Issue::Space));
        }
        if let Err(issue) = c.right {
            right.get_or_insert(Conflict { level, issue });
        }
        if let Err(issue) = c.left {
            left.get_or_insert(Conflict { level, issue });
        }
    }
    // A drawing and its mirror image get mirrored stairs.
    let first = match (right, left) {
        (None, None) => checks[0].garage,
        (None, _) => Side::Right,
        (_, None) => Side::Left,
        (Some(right), Some(left)) => return Err(NoFit { right, left }),
    };
    Ok(Some(Route { first, floors }))
}

/// Convenience entry point for Draft::layouts(), after ordinary draft
/// validation. No derived result is stored in the drawing or its history.
pub fn automatic<'a>(
    layouts: impl IntoIterator<Item = &'a Layout>,
) -> Result<Option<Route>, NoFit> {
    let layouts: Vec<_> = layouts.into_iter().collect();
    let floors = layouts.len();
    if floors < 2 {
        return Ok(None);
    }
    let mut checks = Vec::with_capacity(floors);
    for (level, layout) in layouts.into_iter().enumerate() {
        if layout.upstairs != (level > 0) {
            return Err(NoFit::both(level, Issue::Space));
        }
        let plan = layout
            .plan()
            .map_err(|e| NoFit::both(level, Issue::Layout(e)))?;
        checks.push(assess(&plan, level, floors));
    }
    resolve(&checks)
}

#[cfg(test)]
mod tests {
    use super::super::{
        Design, Finish, Room, RoomDoor, RoomKind, RoomSpec, Row,
        edit::{Edge, Placement},
    };
    use super::*;

    fn blank(floors: usize) -> Vec<Layout> {
        (0..floors)
            .map(|n| {
                let mut l = Layout::blank(28, 18, Design::default().garage);
                l.upstairs = n > 0;
                l
            })
            .collect()
    }

    fn room(min: [f32; 2], max: [f32; 2], kind: RoomKind, door_edge: Edge) -> Placement {
        let floor = Rect::between(min, max);
        let [x, y] = floor.center();
        let side = if x < 0. { Side::Left } else { Side::Right };
        let row = if y < 9. { Row::Front } else { Row::Rear };
        let finish = match kind {
            RoomKind::Aquarium => Finish::Limestone,
            RoomKind::Dining | RoomKind::Living => Finish::Oak,
            _ => Finish::Walnut,
        };
        let door = if matches!(kind, RoomKind::Cinema | RoomKind::Dining) {
            RoomDoor::Double
        } else {
            RoomDoor::Single
        };
        Placement {
            room: Room {
                id: RoomId { side, pair: 0, row },
                floor,
                spec: RoomSpec { kind, door, finish },
            },
            door_edge,
            offset_m: 0.,
            choice: edit::RoomChoice::default(),
        }
    }

    #[test]
    fn junction_follows_the_existing_physical_flight_without_changing_the_drawing() {
        let mut levels = blank(2);
        let living = room([-8., 4.], [-4., 8.], RoomKind::Living, Edge::Right);
        let mut theater = room([-8., 8.], [0., 14.], RoomKind::Cinema, Edge::Front);
        theater.offset_m = 1.5;
        levels[1].rooms = vec![living, theater];
        let before = levels.clone();
        let plans: Vec<_> = levels.iter().map(|l| l.plan().unwrap()).collect();
        let tested = super::super::stair::build(&plans).unwrap();
        let route = automatic(&levels).unwrap().unwrap();
        assert_eq!(route.first, Side::Right);
        let lower = route.floor(0).unwrap();
        let upper = route.floor(1).unwrap();
        assert!(lower.down.is_none() && upper.up.is_none() && route.floor(2).is_none());
        let (up, down) = (lower.up.unwrap(), upper.down.unwrap());
        assert_eq!(down.steps, tested.opening);
        assert_eq!(up.stop, [tested.entry[0], tested.entry[1]]);
        assert_eq!(down.stop, [tested.exit[0], tested.exit[1]]);
        assert!((up.steps.max[1] - LIP - tested.run).abs() < 0.0001);
        assert_eq!(levels, before);
    }

    #[test]
    fn moving_the_theater_one_stick_step_clears_both_flights_without_moving_the_aquarium() {
        // Reproduce the three-storey office save. The second-floor room
        // originally covers the west flight, whichever direction we climb.
        let mut floors = blank(3);
        floors[1]
            .rooms
            .push(room([-8., 4.], [0., 10.], RoomKind::Cinema, Edge::Right));
        floors[2]
            .rooms
            .push(room([-8., 4.], [-2., 8.], RoomKind::Aquarium, Edge::Right));
        let saved = floors.clone();
        let blocked = automatic(&floors).unwrap_err();
        assert_eq!((blocked.right.level, blocked.left.level), (1, 1));
        assert_eq!(floors, saved);
        floors[1].rooms[0].room.floor = Rect::between([-12., 4.], [-4., 10.]);
        let route = automatic(&floors).unwrap().unwrap();
        let middle = route.floor(1).unwrap();
        assert_eq!(middle.down.unwrap().side, Side::Left);
        assert_eq!(middle.up.unwrap().side, Side::Right);
        assert_eq!(route.floor(2).unwrap().down.unwrap().side, Side::Right);
        assert_eq!(floors[2], saved[2]);
    }

    #[test]
    fn blank_stacks_alternate_sides_and_leave_the_centre_hall_clear() {
        assert_eq!(automatic(&blank(1)), Ok(None));
        let stack = blank(19);
        let route = automatic(&stack).unwrap().unwrap();
        assert_eq!(
            route,
            Route {
                first: Side::Right,
                floors: 19
            }
        );
        for i in 0..18 {
            let lower = route.floor(i).unwrap();
            let rise = lower.up.unwrap();
            let arrival = route.floor(i + 1).unwrap().down.unwrap();
            assert_eq!(rise.side, arrival.side);
            assert_eq!(rise.steps.min, arrival.steps.min);
            if let Some(incoming) = lower.down {
                assert_ne!(rise.side, incoming.side);
                let (left, right) = if rise.side == Side::Left {
                    (rise, incoming)
                } else {
                    (incoming, rise)
                };
                assert!(right.barrier.min[0] - left.barrier.max[0] >= 2. * WALK_CLEARANCE);
            }
        }
    }

    #[test]
    fn changing_a_single_room_can_force_a_mirror_or_expose_a_hidden_conflict() {
        let mut levels = blank(2);
        let east = room([1., 4.], [6., 9.], RoomKind::Library, Edge::Right);
        let west = room([-6., 4.], [-1., 9.], RoomKind::Library, Edge::Left);
        levels[0].rooms.push(east);
        let mirror = automatic(&levels).unwrap().unwrap();
        assert_eq!(mirror.first, Side::Left);
        assert_eq!(mirror.floor(0).unwrap().up.unwrap().stop, [-1.60, 10.35]);
        let mut cache = [0, 1].map(|i| assess(&levels[i].plan().unwrap(), i, 2));
        assert_eq!(resolve(&cache), Ok(Some(mirror)));
        levels[1].rooms.push(west);
        cache[1] = assess(&levels[1].plan().unwrap(), 1, 2);
        let neither = resolve(&cache).unwrap_err();
        assert_eq!(
            neither.right,
            Conflict {
                level: 0,
                issue: Issue::Room(east.room.id)
            }
        );
        assert_eq!(
            neither.left,
            Conflict {
                level: 1,
                issue: Issue::Room(west.room.id)
            }
        );
        assert_eq!(automatic(&levels), Err(neither));
        assert!(resolve(&cache[..1]).is_err());
        assert!(resolve(&[cache[1], cache[0]]).is_err());
        levels[0].rooms.clear();
        cache[0] = assess(&levels[0].plan().unwrap(), 0, 2);
        assert_eq!(resolve(&cache).unwrap().unwrap().first, Side::Right);
    }

    #[test]
    fn aquadine_has_an_upper_door_conflict_even_though_its_room_misses_the_guard() {
        let mut pair = blank(2);
        let aquarium = room([-8., 4.], [-2., 8.], RoomKind::Aquarium, Edge::Right);
        let dining = room([3., 6.], [9., 11.], RoomKind::Dining, Edge::Left);
        pair[1].rooms = vec![aquarium, dining];
        assert!(!edit::intersects(
            end(Side::Right, false).barrier,
            dining.room.floor
        ));
        let blocked = automatic(&pair).unwrap_err();
        assert_eq!(
            blocked.right.issue,
            Issue::Door(Entrance::Room(dining.room.id))
        );
        assert_eq!(blocked.left.issue, Issue::Room(aquarium.room.id));
        assert!(pair[1].plan().is_ok());
    }

    #[test]
    fn a_stair_can_seal_an_open_rear_hall_without_touching_a_room_or_door() {
        let mut pair = blank(2);
        pair[1].rooms = vec![
            room([-14., 4.], [0., 8.], RoomKind::Living, Edge::Front),
            room([3., 4.], [14., 8.], RoomKind::Living, Edge::Front),
        ];
        let before = pair[1].plan().unwrap();
        let conflict = automatic(&pair).unwrap_err();
        assert_eq!(
            conflict.right.issue,
            Issue::Layout(LayoutError::UnreachableFloor)
        );
        assert_eq!(pair[1].plan().unwrap(), before);
    }

    #[test]
    fn older_landing_only_design_stays_valid_and_shallow_houses_need_more_space() {
        let mut pair = blank(2);
        let r = room([-3., 3.], [3., 8.], RoomKind::Library, Edge::Rear);
        pair[1].rooms.push(r);
        pair[1].check_landing().unwrap();
        let original = pair[1].plan().unwrap();
        let blocked = automatic(&pair).unwrap_err();
        assert_eq!(blocked.right.issue, Issue::Room(r.room.id));
        assert_eq!(blocked.left.issue, Issue::Room(r.room.id));
        assert_eq!(pair[1].plan().unwrap(), original);
        for l in &mut pair {
            let upstairs = l.upstairs;
            *l = Layout::blank(28, 10, Design::default().garage);
            l.upstairs = upstairs;
        }
        assert_eq!(automatic(&pair), Err(NoFit::both(0, Issue::Space)));
    }
}
