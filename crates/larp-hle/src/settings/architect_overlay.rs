//! Drawing geometry shared by the desk and the editor overlay. The renderer
//! never borrows the live room, its props, or the player's edit history.

/// A flight of stairs as one floor sees it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stair {
    /// Its foot with the guards, or its opening.
    pub area: [f32; 4],
    /// The way to walk to the other floor, one metre along x or y.
    pub walk: [f32; 2],
    /// Treads within the area, or zero for a slope.
    pub steps: usize,
}

/// Local metres. Rectangles are [min_x, min_y, max_x, max_y], with the
/// front of the house at min_y. A drag can supply its corners in either order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Floorplan {
    pub bounds: [f32; 4],
    /// Zero-based storey and total storeys.
    pub level: usize,
    pub count: usize,
    /// What stairs would take where a room is in their way.
    pub landing: Option<[f32; 4]>,
    /// To the next floor and to the one below, from the house as it will be
    /// built.
    pub stair_up: Option<Stair>,
    pub stair_down: Option<Stair>,
    pub rooms: Vec<[f32; 4]>,
    /// Room type and floor finish for each committed rectangle, in room order.
    pub labels: Vec<(&'static str, &'static str)>,
    pub cursor: [f32; 2],
    pub active: Option<[f32; 4]>,
    pub doors: Vec<[f32; 2]>,
    /// Opening widths in metres, in the same order as the door centres.
    pub door_widths: Vec<f32>,
    /// From the house as it will be built, as the rooms are. Glass is a thin
    /// strip in its wall and `water` an aquarium.
    pub glass: Vec<[f32; 4]>,
    pub furniture: Vec<[f32; 4]>,
    pub water: Vec<[f32; 4]>,
    /// The outside wall being changed: street, garden, left or right.
    pub wall: Option<usize>,
    pub invalid: bool,
}

/// The desk first supplies the geometry, then the matching architect_hint.
/// Keep this half of the update private until the hint commits both together.
/// Closing or replacing the session discards any unfinished update.
pub fn publish(next: Option<Floorplan>) {
    let mut guard = super::session();
    if let Some(s) = guard.as_mut().filter(|s| s.mode == super::Mode::Architect) {
        s.pending_plan = next;
    }
}
