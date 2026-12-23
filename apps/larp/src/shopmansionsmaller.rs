//! What a player can do about a drawing without a place for its stairs. A door
//! which moves along its wall has never helped. A room which is a little
//! smaller on one side mostly does.
#![cfg_attr(not(test), allow(dead_code, reason = "for the advice of the desk"))]
use super::super::mansionplan::{
    Plan,
    edit::{Edge, Layout},
    shaft,
};
use super::house::{self, Choices};
use super::preview;

/// One side of one room, moved inwards.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(in super::super) struct Smaller {
    /// The floor from zero, and the place of the room in its layout.
    pub level: usize,
    pub room: usize,
    pub side: Edge,
    pub metres: f32,
}

const STEPS: [f32; 3] = [0.5, 1., 1.5];
const SIDES: [Edge; 4] = [Edge::Front, Edge::Rear, Edge::Left, Edge::Right];
/// Most drawings which are tried, for a player waits for the answer. A limit in
/// seconds would give another answer on another day.
const DRAWINGS: usize = 160;

impl Smaller {
    /// The floor it is on with this room changed. None if that is no drawing.
    pub fn apply(&self, layout: &Layout) -> Option<Layout> {
        let mut l = layout.clone();
        let floor = &mut l.rooms.get_mut(self.room)?.room.floor;
        match self.side {
            Edge::Front => floor.min[1] += self.metres,
            Edge::Rear => floor.max[1] -= self.metres,
            Edge::Left => floor.min[0] += self.metres,
            Edge::Right => floor.max[0] -= self.metres,
        }
        l.plan().is_ok().then_some(l)
    }
}

fn stands(plans: &[Plan], choices: Choices) -> bool {
    house::built(plans, choices)
        .is_ok_and(|(plans, c, _)| shaft::find(&plans, c.stair, c.make).is_ok())
}

/// The smallest change which gives this drawing its stairs. Of equal ones that
/// which costs a room the fewest pieces of furniture, and then the first. No
/// room is left without furniture. None if there is no such change, or if the
/// drawing has its stairs.
pub(in super::super) fn smaller(layouts: &[Layout]) -> Option<Smaller> {
    let plans: Result<Vec<_>, _> = layouts.iter().map(Layout::plan).collect();
    let (plans, choices) = (plans.ok()?, preview::choices(layouts));
    if stands(&plans, choices) {
        return None;
    }
    let mut tries = 0;
    for metres in STEPS {
        let mut best: Option<(usize, Smaller)> = None;
        for (level, layout) in layouts.iter().enumerate() {
            for room in 0..layout.rooms.len() {
                for side in SIDES {
                    let one = Smaller {
                        level,
                        room,
                        side,
                        metres,
                    };
                    let Some(changed) = one.apply(layout) else {
                        continue;
                    };
                    tries += 1;
                    if tries > DRAWINGS {
                        return best.map(|b| b.1);
                    }
                    let mut next = plans.clone();
                    next[level] = changed.plan().ok()?;
                    if !stands(&next, choices) {
                        continue;
                    }
                    let [before, after] =
                        [layout, &changed].map(|l| house::furniture(l, room).unwrap_or(0));
                    if before > 0 && after == 0 {
                        continue;
                    }
                    let loss = before.saturating_sub(after);
                    if best.is_none_or(|b| loss < b.0) {
                        best = Some((loss, one));
                    }
                }
            }
        }
        if best.is_some() {
            return best.map(|b| b.1);
        }
    }
    None
}
