//! Optional non-colliding caps on the exposed ends of stacked room returns.
//! Stock end caps remain available via build(). The optional trial() variant
//! also covers the doorway reveals and tops on supported uppermost decks.
//! Apply Face::pose with collision and ground snapping disabled.
use super::{Axis, Entrance, Plan, Rect, Span, walls};

// HomeScout 20261219-211546-658, nominal bounds at log line 381,
// loaded bounds at 571. Turning X upright puts the short Z edge along
// the wall. A pair with a vertical lap conceals the full partition height.
pub const MODEL: &str = "prop_am_ld_mission_ds13_marble_01a";
pub const SCALE: f32 = 2.24;
pub const PITCH: f32 = -90.;
const WIDTH: f32 = 0.552734 * SCALE;
const HALF_HEIGHT: f32 = 0.49707 * SCALE;
const TOP: f32 = 3.59424;
// Assumed visible surface. If the probe shows the reverse, +0.005371
// selects the other nominal face and reverses both headings.
const FACE_Y: f32 = -0.057129;
const LIMIT: usize = 32;

// Three stock-mesh placements. The reveal is just over the widest 1.518 m
// staggered return. Two smaller slabs laid flat span its entire top.
const REVEAL_SCALE: f32 = 2.75;
const TOP_SCALE: f32 = 1.535;
const RECESS: f32 = 0.014;
const STOCK_LENGTH: f32 = 0.99414;
const STOCK_WIDTH: f32 = 0.552734;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face {
    End,
    Reveal,
    Top,
}

impl Face {
    // The trial's Extra -> Prop transport has no profile field. Reserve
    // three distinct tilts for this model only. The QA spawn hook must
    // replace the whole rotation with pose() before applying native scale.
    pub fn tilt(self) -> f32 {
        match self {
            Self::End => 0.,
            Self::Reveal => 180.,
            Self::Top => -90.,
        }
    }

    pub fn from_tilt(tilt: f32) -> Option<Self> {
        [Self::End, Self::Reveal, Self::Top]
            .into_iter()
            .find(|face| face.tilt() == tilt)
    }

    /// Rotation about local X, Y, then world Z in degrees, and uniform scale.
    pub fn pose(self, heading: f32) -> ([f32; 3], f32) {
        match self {
            Self::End => ([0., PITCH, heading], SCALE),
            Self::Reveal => ([0., PITCH, heading], REVEAL_SCALE),
            Self::Top => ([-90., 0., heading], TOP_SCALE),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Panel {
    pub at: [f32; 3],
    pub heading: f32,
    pub face: Face,
}

impl Panel {
    // Project the loaded bounds, including the small mesh overrun, into
    // plan space. Every heading is a multiple of 90 degrees.
    fn footprint(&self) -> Rect {
        let (s, c) = self.heading.to_radians().sin_cos();
        let scale = self.face.pose(self.heading).1;
        let xy = |x: f32, y: f32| {
            [
                self.at[0] + scale * (x * c - y * s),
                self.at[1] + scale * (x * s + y * c),
            ]
        };
        let (lo, hi) = match self.face {
            Face::End | Face::Reveal => ([-0.276367, -0.05806032], [0.276367, 0.0070177773]),
            Face::Top => ([-0.49707, -0.276367], [0.49756396, 0.276367]),
        };
        Rect::between(xy(lo[0], lo[1]), xy(hi[0], hi[1]))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Deck {
    pub walls: Vec<walls::Panel>,
    pub caps: Vec<Panel>,
}
fn intersects(a: Rect, b: Rect) -> bool {
    (0..2).all(|i| a.min[i] < b.max[i] && b.min[i] < a.max[i])
}

// Use the placed geometry, including the stagger and any offset selected
// to clear a crossing wall. Never cap an empty or incomplete return.
fn stack(w: Span, along: usize, panels: &[walls::Panel]) -> Option<Rect> {
    let across = 1 - along;
    let mut posts: Vec<_> = panels
        .iter()
        .filter(|p| p.model == "prop_am_wall_partition_01a" && p.heading == 90. * across as f32)
        .map(|p| p.footprint())
        .filter(|r| {
            r.min[along] >= w.low
                && r.max[along] <= w.high
                && r.min[across] < w.at
                && r.max[across] > w.at
        })
        .collect();
    posts.sort_by(|a, b| a.min[along].total_cmp(&b.min[along]));
    let mut bounds = *posts.first()?;
    for &p in &posts[1..] {
        if bounds.max[along] < p.min[along] {
            return None;
        }
        bounds = bounds.union(p);
    }
    (bounds.min[along] - w.low < 0.003
        && w.high - bounds.max[along] < 0.003
        && bounds.max[across] - bounds.min[across] <= 1.52)
        .then_some(bounds)
}

fn keep_clear(plan: &Plan) -> Vec<Rect> {
    let mut keep_clear = vec![plan.garage.floor, plan.garage.driveway];
    for d in &plan.doors {
        let s = d.span;
        keep_clear.push(match s.axis {
            Axis::X => Rect::between([s.low, s.at - 0.6], [s.high, s.at + 0.6]),
            Axis::Y => Rect::between([s.at - 0.6, s.low], [s.at + 0.6, s.high]),
        });
    }
    keep_clear
}

fn end_caps(w: Span, bounds: Rect) -> Vec<Panel> {
    let along = usize::from(w.axis == Axis::Y);
    let across = 1 - along;
    let mut caps = Vec::with_capacity(4);
    for (sign, end) in [(-1., bounds.min[across]), (1., bounds.max[across])] {
        let heading = match (w.axis, sign * FACE_Y > 0.) {
            (Axis::X, true) => 0.,
            (Axis::X, false) => 180.,
            (Axis::Y, true) => 270.,
            (Axis::Y, false) => 90.,
        };
        for (z, lift) in [(HALF_HEIGHT - 0.003, 0.007), (TOP - HALF_HEIGHT, 0.011)] {
            let mut at = [0., 0., z];
            at[along] = (w.low + w.high) * 0.5;
            at[across] = end + sign * (lift - FACE_Y.abs() * SCALE);
            caps.push(Panel {
                at,
                heading,
                face: Face::End,
            });
        }
    }
    caps
}

/// Only treat room-door returns which fit this stock width. Reserve both
/// approaches to every door, even those on perpendicular walls. Skip the
/// whole return if either end lacks clearance or space in the prop budget.
pub fn build(plan: &Plan, structure: &[walls::Panel]) -> Vec<Panel> {
    let keep_clear = keep_clear(plan);
    let mut caps = Vec::new();
    for &w in &plan.walls {
        if !(0.008..=0.030).contains(&(w.high - w.low - WIDTH))
            || !plan.doors.iter().any(|d| {
                matches!(d.entrance, Entrance::Room(_))
                    && w.collinear(d.span)
                    && (w.low == d.span.high || w.high == d.span.low)
            })
        {
            continue;
        }
        let along = usize::from(w.axis == Axis::Y);
        let across = 1 - along;
        let Some(bounds) = stack(w, along, structure) else {
            continue;
        };
        // Loaded mesh overrun and alternating lap are both inside 17 mm.
        let mut envelope = bounds;
        envelope.min[across] -= 0.017;
        envelope.max[across] += 0.017;
        if keep_clear.iter().any(|&r| intersects(r, envelope)) {
            continue;
        }
        caps.extend(end_caps(w, bounds));
        if caps.len() == LIMIT {
            break;
        }
    }
    caps
}

// An eligible pier touches a room doorway at exactly one end. Two doorways
// sharing a pier would need a second reveal and a different clearance check.
#[derive(Clone, Copy)]
struct Return {
    wall: Span,
    cut: Span,
    sign: f32,
}

impl Return {
    fn trim(wall: Span, plan: &Plan) -> Option<Self> {
        let mut openings = plan.doors.iter().filter(|d| {
            matches!(d.entrance, Entrance::Room(_))
                && wall.collinear(d.span)
                && (wall.low == d.span.high || wall.high == d.span.low)
        });
        let door = openings.next()?;
        if openings.next().is_some() {
            return None;
        }
        let mut cut = wall;
        let sign = if wall.high == door.span.low {
            cut.high -= RECESS;
            1.
        } else {
            cut.low += RECESS;
            -1.
        };
        Some(Self { wall, cut, sign })
    }

    fn extras(&self, bounds: Rect) -> [Panel; 4] {
        let along = usize::from(self.wall.axis == Axis::Y);
        let across = 1 - along;
        let end = if self.sign > 0. {
            bounds.max[along]
        } else {
            bounds.min[along]
        };
        let middle = bounds.center()[across];
        let heading = match (self.wall.axis, self.sign > 0.) {
            (Axis::X, true) => 90.,
            (Axis::X, false) => 270.,
            (Axis::Y, true) => 180.,
            (Axis::Y, false) => 0.,
        };
        // The original 2 mm wall margin plus the 14 mm recess leaves
        // >2.4 mm clear even at the loaded face of the upper panel.
        let half = STOCK_LENGTH * REVEAL_SCALE * 0.5;
        let reveal = |z, lift: f32| {
            let mut at = [0., 0., z];
            at[along] = end + self.sign * (lift + FACE_Y * REVEAL_SCALE);
            at[across] = middle;
            Panel {
                at,
                heading,
                face: Face::Reveal,
            }
        };
        // X lies across the pier and -Y faces up. Match the original
        // end caps along the run. Their centre stays on the uncut wall.
        let offset = (WIDTH - STOCK_WIDTH * TOP_SCALE) * 0.5;
        let top = |shift: f32, lift: f32| {
            let mut at = [0., 0., TOP + lift + FACE_Y * TOP_SCALE];
            at[along] = self.wall.center()[along] + shift;
            at[across] = middle;
            Panel {
                at,
                heading: 90. * across as f32,
                face: Face::Top,
            }
        };
        [
            reveal(half - 0.003, 0.009),
            reveal(TOP - half, 0.011),
            top(-offset, 0.007),
            top(offset, 0.011),
        ]
    }
}

// Only the trial's temporary copy is shortened. The saved plan, door spans,
// unmodified wall planner and the normal 2 mm structural margin stay intact.
fn upgrade(plan: &Plan, stock: &Deck, budget: usize) -> Option<Deck> {
    let mut physical = plan.clone();
    let mut returns = Vec::new();
    for wall in &mut physical.walls {
        if wall.high - wall.low == 1.25
            && plan.doors.iter().any(|d| {
                matches!(d.entrance, Entrance::Room(_))
                    && wall.collinear(d.span)
                    && (wall.low == d.span.high || wall.high == d.span.low)
            })
        {
            let r = Return::trim(*wall, plan)?;
            *wall = r.cut;
            returns.push(r);
        }
    }
    if returns.is_empty() || stock.caps.len() + 4 * returns.len() > budget {
        return None;
    }
    let walls = walls::panels(&physical).ok()?;
    // Reject a change of return orientation, stagger or support. Each
    // original vertical collision ray must still hit the same wall panel.
    if walls.len() != stock.walls.len() {
        return None;
    }
    for (old, new) in stock.walls.iter().zip(&walls) {
        let p = old.footprint().center();
        let r = new.footprint();
        let long = usize::from(old.heading == 90.);
        if old.model != new.model
            || old.heading != new.heading
            || old.at[long] != new.at[long]
            || (0..2).any(|i| p[i] <= r.min[i] || p[i] >= r.max[i])
        {
            return None;
        }
    }

    let mut caps = stock.caps.clone();
    for r in returns {
        let along = usize::from(r.wall.axis == Axis::Y);
        let across = 1 - along;
        let before = stack(r.wall, along, &stock.walls)?;
        let bounds = stack(r.cut, along, &walls)?;
        // Keep the stock sides only when they match the new supports.
        if bounds.min[across] != before.min[across]
            || bounds.max[across] != before.max[across]
            || !end_caps(r.wall, before)
                .iter()
                .all(|p| stock.caps.contains(p))
        {
            return None;
        }
        caps.extend(r.extras(bounds));
    }
    let clear = keep_clear(plan);
    for (i, p) in caps.iter().enumerate() {
        let mut envelope = p.footprint();
        for j in 0..2 {
            envelope.min[j] -= 0.001;
            envelope.max[j] += 0.001;
        }
        if clear.iter().any(|&r| intersects(r, envelope))
            || caps[..i].iter().any(|other| p.at == other.at)
            || !p.at.into_iter().all(f32::is_finite)
        {
            return None;
        }
    }
    Some(Deck { walls, caps })
}

/// Supply the FINAL number of slots available for caps on this deck, after
/// every mandatory slab, finish, wall and reserved furnishing. Use the returned
/// walls for spawning, furnishing clearance and all probes. Never truncate an
/// upgraded deck: if the budget changes, call this again with the new limit.
/// Only a bad original wall plan returns an error. A failed optional upgrade
/// leaves every stock wall and the usual complete four-panel groups intact.
pub fn trial(
    plan: &Plan,
    level: usize,
    levels: usize,
    cap_budget: usize,
) -> Result<Deck, walls::WallError> {
    let walls = walls::panels(plan)?;
    let caps = build(plan, &walls);
    let mut stock = Deck { walls, caps };
    let budget = cap_budget.min(LIMIT);
    if level > 0
        && level == levels.saturating_sub(1)
        && plan
            .doors
            .iter()
            .all(|d| matches!(d.entrance, Entrance::Room(_)))
        && let Some(deck) = upgrade(plan, &stock, budget)
    {
        return Ok(deck);
    }
    stock.caps.truncate(budget / 4 * 4);
    Ok(stock)
}

#[cfg(test)]
mod tests {
    use super::super::{
        Design, Door, RoomDoor,
        edit::{Edge, Layout},
    };
    use super::*;

    fn room(l: &mut Layout, floor: Rect, edge: Edge) {
        let mut p = Layout::from_design(&Design::default()).unwrap().rooms[l.rooms.len()];
        p.room.floor = floor;
        p.room.spec.door = RoomDoor::Single;
        p.door_edge = edge;
        p.offset_m = 0.;
        l.rooms.push(p);
    }

    // After the Y rotation, local Z maps to -X and local X points up.
    fn corner(p: Panel, y: f32, z: f32) -> [f32; 2] {
        let (s, c) = p.heading.to_radians().sin_cos();
        [
            p.at[0] + SCALE * (-z * c - y * s),
            p.at[1] + SCALE * (-z * s + y * c),
        ]
    }

    fn check(plan: &Plan, caps: &[Panel]) {
        assert_eq!(PITCH, -90.);
        assert!(caps.len() <= LIMIT);
        for (i, &p) in caps.iter().enumerate() {
            assert!(!caps[..i].contains(&p));
            let r = Rect::between(
                corner(p, -0.05806032, -0.276367),
                corner(p, 0.0070177773, 0.276367),
            );
            assert!(!intersects(r, plan.garage.floor));
            assert!(!intersects(r, plan.garage.driveway));
            for d in &plan.doors {
                let s = d.span;
                let along = usize::from(s.axis == Axis::Y);
                let across = 1 - along;
                assert!(
                    r.max[along] <= s.low
                        || r.min[along] >= s.high
                        || r.min[across] >= s.at + 0.6
                        || r.max[across] <= s.at - 0.6
                );
            }
        }
        for pair in caps.chunks_exact(2) {
            let [bottom, top] = [pair[0], pair[1]];
            assert_eq!(bottom.heading, top.heading);
            assert!(bottom.at[2] - HALF_HEIGHT <= 0.);
            assert!(top.at[2] + HALF_HEIGHT >= TOP - 0.0001);
            assert!(bottom.at[2] + HALF_HEIGHT > top.at[2] - HALF_HEIGHT);
            assert!(
                ((top.at[0] - bottom.at[0]).hypot(top.at[1] - bottom.at[1]) - 0.004).abs() < 0.0001
            );
        }
    }

    #[test]
    fn both_faces_of_four_returns_are_covered_without_losing_the_openings() {
        let mut l = Layout::blank(28, 18, Design::default().garage);
        room(&mut l, Rect::between([-14., 0.], [-8., 4.]), Edge::Right);
        room(&mut l, Rect::between([-8., 0.], [-4., 4.]), Edge::Right);
        let plan = l.plan().unwrap();
        let structure = walls::panels(&plan).unwrap();
        let caps = build(&plan, &structure);
        assert_eq!(caps.len(), 16);
        check(&plan, &caps);
        for x in [-8., -4.] {
            for y in [0.625, 3.375] {
                for (sign, end) in [(-1., x - 0.75), (1., x + 0.768)] {
                    let n = caps
                        .iter()
                        .filter(|&&p| {
                            let [u, v] = corner(p, FACE_Y, 0.);
                            (v - y).abs() < 0.0001 && (0.006..0.012).contains(&((u - end) * sign))
                        })
                        .count();
                    assert_eq!(n, 2);
                }
            }
        }
    }

    #[test]
    fn either_axis_requires_real_support_and_clear_approaches() {
        for edge in [Edge::Left, Edge::Right, Edge::Rear, Edge::Front] {
            let mut l = Layout::blank(28, 18, Design::default().garage);
            room(&mut l, Rect::between([-9., 3.], [-5., 7.]), edge);
            let mut plan = l.plan().unwrap();
            let structure = walls::panels(&plan).unwrap();
            assert!(build(&plan, &[]).is_empty());
            let caps = build(&plan, &structure);
            assert_eq!(caps.len(), 8);
            check(&plan, &caps);
            if edge == Edge::Right {
                // Another approach just beyond the post end would be
                // blocked by the cap, so omit this whole stack.
                plan.doors.push(Door {
                    entrance: Entrance::Garden,
                    span: Span::new(Axis::X, 3.5, -4.227, -3.),
                    height: 2.5,
                });
                let remaining = build(&plan, &structure);
                assert_eq!(remaining.len(), 4);
                check(&plan, &remaining);
            }
        }
    }

    fn junction() -> Plan {
        let mut l = Layout::blank(28, 18, Design::default().garage);
        l.upstairs = true;
        room(&mut l, Rect::between([-8., 4.], [-4., 8.]), Edge::Right);
        room(&mut l, Rect::between([-8., 8.], [0., 14.]), Edge::Front);
        let theater = &mut l.rooms[1];
        theater.room.spec.kind = super::super::RoomKind::Cinema;
        theater.room.spec.door = RoomDoor::Double;
        theater.offset_m = 1.5;
        l.plan().unwrap()
    }

    // Project all eight measured corners using the rotation sent to the
    // spawn hook, independently of the planner's quarter-turn envelope.
    fn projected(p: Panel) -> ([f32; 3], [f32; 3]) {
        let face = Face::from_tilt(p.face.tilt()).unwrap();
        assert_eq!(face, p.face);
        let ([a, b, c], scale) = face.pose(p.heading);
        let (sa, ca) = a.to_radians().sin_cos();
        let (sb, cb) = b.to_radians().sin_cos();
        let (sc, cc) = c.to_radians().sin_cos();
        let mut low = [f32::INFINITY; 3];
        let mut high = [f32::NEG_INFINITY; 3];
        for x in [-0.49707, 0.49756396] {
            for y in [-0.05806032, 0.0070177773] {
                for z in [-0.276367, 0.276367] {
                    let (v, w) = (ca * y - sa * z, sa * y + ca * z);
                    let (u, h) = (cb * x + sb * w, cb * w - sb * x);
                    let q = [cc * u - sc * v, sc * u + cc * v, h];
                    for i in 0..3 {
                        let t = p.at[i] + scale * q[i];
                        low[i] = low[i].min(t);
                        high[i] = high[i].max(t);
                    }
                }
            }
        }
        (low, high)
    }

    fn check_trim(plan: &Plan, deck: &Deck) {
        let stock = walls::panels(plan).unwrap();
        assert_eq!(stock.len(), deck.walls.len());
        for (old, new) in stock.iter().zip(&deck.walls) {
            let xy = old.footprint().center();
            let r = new.footprint();
            assert_eq!(old.model, new.model);
            assert_eq!(old.heading, new.heading);
            assert_eq!(new.at[2], 0.);
            assert!((0..2).all(|i| r.min[i] < xy[i] && xy[i] < r.max[i]));
        }
        let clear = keep_clear(plan);
        for wall in &deck.walls {
            // The upper house perimeter may meet the ground-floor garage.
            assert!(clear[2..].iter().all(|&r| !intersects(r, wall.footprint())));
        }
        for &p in &deck.caps {
            let (lo, hi) = projected(p);
            let xy = Rect::between([lo[0], lo[1]], [hi[0], hi[1]]);
            for i in 0..2 {
                assert!((xy.min[i] - p.footprint().min[i]).abs() < 1e-5);
                assert!((xy.max[i] - p.footprint().max[i]).abs() < 1e-5);
            }
            assert!(clear.iter().all(|&r| !intersects(r, xy)));
            assert!(lo[2] >= -0.004 && hi[2] < TOP + 0.014);
        }

        // Each opening remains clear on both sides at the same three
        // sample positions used by the trial's door collision survey.
        for d in &plan.doors {
            let axis = usize::from(d.span.axis == Axis::Y);
            for offset in [-0.35, 0., 0.35] {
                let mut xy = d.span.center();
                xy[axis] += offset;
                for panel in &deck.walls {
                    let r = panel.footprint();
                    assert!((0..2).any(|i| xy[i] < r.min[i] || xy[i] > r.max[i]));
                }
            }
        }
    }

    #[test]
    fn junction_wraps_three_returns_and_preserves_the_wall_and_door_probes() {
        let plan = junction();
        let saved = plan.clone();
        let deck = trial(&plan, 1, 2, 24).unwrap();
        assert_eq!(plan, saved);
        let ground = Layout::blank(28, 18, Design::default().garage)
            .plan()
            .unwrap();
        assert_eq!(walls::panels(&ground).unwrap().len() + deck.walls.len(), 77);
        let sides = build(&plan, &walls::panels(&plan).unwrap());
        assert_eq!(sides.len(), 12);
        assert_eq!(deck.caps.len(), 24);
        assert!(deck.caps.starts_with(&sides));
        check_trim(&plan, &deck);
        let mut groups = deck.caps[sides.len()..].chunks_exact(4);
        for &w in &plan.walls {
            if w.high - w.low != 1.25 {
                continue;
            }
            let Some(r) = Return::trim(w, &plan) else {
                continue;
            };
            let parts = groups.next().unwrap();
            let along = usize::from(w.axis == Axis::Y);
            let across = 1 - along;
            let bounds = stack(r.cut, along, &deck.walls).unwrap();
            let opening = if r.sign > 0. { w.high } else { w.low };
            let edge = if r.sign > 0. {
                bounds.max[along]
            } else {
                bounds.min[along]
            };
            assert!(((opening - edge).abs() - 0.016).abs() < 1e-5);
            for &piece in &parts[..2] {
                assert_eq!(piece.face, Face::Reveal);
                let (lo, hi) = projected(piece);
                assert!(lo[across] <= bounds.min[across] && hi[across] >= bounds.max[across]);
                let face = if r.sign > 0. { hi[along] } else { lo[along] };
                assert!((0.002..0.005).contains(&((opening - face) * r.sign)));
            }
            let (bottom, seam) = projected(parts[0]);
            let (lap, top) = projected(parts[1]);
            assert!(bottom[2] <= 0. && seam[2] > lap[2] && top[2] >= TOP);

            let mut covered = w.low + 0.006;
            for &piece in &parts[2..] {
                assert_eq!(piece.face, Face::Top);
                let (lo, hi) = projected(piece);
                assert!(lo[2] < TOP && hi[2] > TOP);
                assert!(lo[across] <= bounds.min[across] && hi[across] >= bounds.max[across]);
                assert!(lo[along] <= covered);
                covered = hi[along];
            }
            assert!(covered >= w.high - 0.006);
        }
        assert!(groups.next().is_none());
    }

    #[test]
    fn both_reveals_fit_all_four_room_edges() {
        for edge in [Edge::Left, Edge::Right, Edge::Rear, Edge::Front] {
            let mut l = Layout::blank(28, 18, Design::default().garage);
            l.upstairs = true;
            room(&mut l, Rect::between([-9., 3.], [-5., 7.]), edge);
            let plan = l.plan().unwrap();
            let deck = trial(&plan, 2, 3, LIMIT).unwrap();
            assert_eq!(deck.caps.len(), 16);
            check_trim(&plan, &deck);
        }
    }

    #[test]
    fn budget_and_storey_guards_keep_the_original_wall_plan_and_caps() {
        let plan = junction();
        let walls = walls::panels(&plan).unwrap();
        let sides = build(&plan, &walls);
        for (level, levels, budget) in [
            (0, 1, 32),
            (0, 2, 32),
            (1, 3, 32),
            (1, 2, 23),
            (1, 2, 16),
            (1, 2, 12),
            (1, 2, 11),
            (1, 2, 0),
        ] {
            let deck = trial(&plan, level, levels, budget).unwrap();
            assert_eq!(deck.walls, walls);
            assert_eq!(deck.caps, sides[..sides.len().min(budget / 4 * 4)]);
        }
    }

    #[test]
    fn missing_end_support_cannot_leave_a_recessed_stack() {
        let plan = junction();
        let walls = walls::panels(&plan).unwrap();
        let mut caps = build(&plan, &walls);
        caps.truncate(8);
        let stock = Deck { walls, caps };
        assert!(upgrade(&plan, &stock, LIMIT).is_none());
    }
}
