//! Upright, unscaled partitions in house coordinates. Use the already merged
//! and cut wall runs. Doorways stay open all the way to the top of the panels.
use super::{Axis, Door, Entrance, Plan, Rect, Span};

// Loaded XY bounding boxes, IslandBuy 20261216-105133 and HomeScout
// 20261219-211546. The origin is about 6 mm above the mesh bottom. Placing
// it on the finished floor puts the top at 3.59424 m for all four models.
struct Stock {
    model: &'static str,
    min: [f32; 2],
    max: [f32; 2],
}

const STOCK: [Stock; 4] = [
    Stock {
        model: "prop_am_wall_partition_01a",
        min: [-0.75, -0.109863],
        max: [0.75, 0.109863],
    },
    Stock {
        model: "prefab_am_wall_partition_02a",
        min: [-1.5, -0.10998995],
        max: [1.5000114, 0.10998995],
    },
    Stock {
        model: "prefab_am_wall_partition_03a",
        min: [-2.250249, -0.11010009],
        max: [2.2502651, 0.116904095],
    },
    Stock {
        model: "prefab_am_wall_partition_04a",
        min: [-3., -0.109990455],
        max: [3.0000055, 0.105957],
    },
];

// Leave 2 mm at the jamb for world coordinate rounding. Stagger overlapping
// panels across the wall like the full-size room, within its 15 cm half-width.
const JAMB: f32 = 0.002;
const STAGGER: f32 = 0.018;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Panel {
    pub model: &'static str,
    pub at: [f32; 3],
    pub heading: f32,
    footprint: Rect,
}

impl Panel {
    pub fn footprint(&self) -> Rect {
        self.footprint
    }
}

impl Stock {
    fn length(&self) -> f32 {
        self.max[0] - self.min[0]
    }

    fn place(&self, axis: Axis, along: f32, across: f32) -> Panel {
        let (at, heading, min, max) = match axis {
            Axis::X => ([along, across, 0.], 0., self.min, self.max),
            Axis::Y => (
                [across, along, 0.],
                90.,
                [-self.max[1], self.min[0]],
                [-self.min[1], self.max[0]],
            ),
        };
        Panel {
            model: self.model,
            at,
            heading,
            footprint: Rect {
                min: std::array::from_fn(|i| at[i] + min[i]),
                max: std::array::from_fn(|i| at[i] + max[i]),
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WallError {
    InvalidGeometry,
    TooShort(Span),
    BlockedDoor(Entrance),
    NoClearReturn(Span),
    CoincidentFaces(Span),
}

impl WallError {
    pub fn reason(&self) -> &'static str {
        match self {
            Self::InvalidGeometry => "Check the wall and doorway dimensions.",
            Self::TooShort(_) => "Leave at least 0.25 m of wall between openings.",
            Self::BlockedDoor(_) => "Move the doorway farther from the crossing wall.",
            Self::NoClearReturn(_) => "Leave more space beside the door for a short wall.",
            Self::CoincidentFaces(_) => "Move a wall or doorway to separate overlapping panels.",
        }
    }
}

fn overlaps(a: Rect, b: Rect) -> bool {
    (0..2).all(|i| a.min[i] < b.max[i] && b.min[i] < a.max[i])
}

fn valid(span: Span) -> bool {
    span.low < span.high
        && [span.low, span.high, span.at]
            .into_iter()
            .all(|v| (-256.0..=256.).contains(&v))
}

// Protect the entire aperture, including the approach on both sides, against
// perpendicular walls as well as the ends of panels on the door's own wall.
pub(super) fn passage(plan: &Plan, door: Door) -> Result<Rect, WallError> {
    let s = door.span;
    let across = usize::from(s.axis == Axis::X);
    let (mut low, mut high) = (s.at - 0.6, s.at + 0.6);
    if let Entrance::Vehicle(i) = door.entrance {
        let bay = plan
            .garage
            .bays
            .get(i as usize)
            .ok_or(WallError::InvalidGeometry)?;
        for r in [bay.floor, plan.garage.driveway] {
            low = low.min(r.min[across]);
            high = high.max(r.max[across]);
        }
    }
    Ok(match s.axis {
        Axis::X => Rect::between([s.low, low], [s.high, high]),
        Axis::Y => Rect::between([low, s.low], [high, s.high]),
    })
}

// Work from one end and tuck the final panel back against the other jamb.
// The narrower stocks fill the end of a run without scaling any collision.
fn straight(w: Span, out: &mut Vec<Panel>) {
    let length = w.high - w.low;
    if let Some(s) = STOCK
        .iter()
        .find(|s| (0.0..=3. * JAMB).contains(&(length - s.length())))
    {
        out.push(s.place(w.axis, w.low + (length - s.length()) * 0.5 - s.min[0], w.at));
        return;
    }
    let (mut start, end) = (w.low + JAMB, w.high - JAMB);
    let available = end - start;
    // Four 6 m panels with three 2 mm laps leave a sliver at the
    // end of a 24 m wall. A fifth panel would overlap the last end
    // face. Share the available lap evenly and keep both jambs fixed.
    let long = &STOCK[3];
    let count = (available / long.length()).ceil() as usize;
    if count > 1 {
        let step = (available - long.length()) / (count - 1) as f32;
        if (0.0005..JAMB).contains(&(long.length() - step)) {
            for i in 0..count {
                let along = start + step * i as f32 - long.min[0];
                out.push(long.place(w.axis, along, w.at + STAGGER * (i % 2) as f32));
            }
            return;
        }
    }
    let mut stagger = 0.;
    loop {
        let remaining = end - start;
        if let Some(s) = STOCK
            .iter()
            .find(|s| s.length() >= remaining && s.length() <= available)
        {
            out.push(s.place(w.axis, end - s.max[0], w.at + stagger));
            break;
        }
        let stock = STOCK
            .iter()
            .rev()
            .find(|s| s.length() < remaining)
            .unwrap_or(&STOCK[0]);
        out.push(stock.place(w.axis, start - stock.min[0], w.at + stagger));
        start += stock.length() - JAMB;
        stagger = STAGGER - stagger;
    }
}

// A short post uses the 22 cm thickness of the smallest partition. Overlap
// returns across the post and alternate their depths so the end faces differ.
// Vehicle returns project outward along the driveway, never into the bays.
fn returns(
    plan: &Plan,
    w: Span,
    passages: &[(Entrance, Rect)],
    out: &mut Vec<Panel>,
) -> Result<(), WallError> {
    let stock = &STOCK[0];
    let width = stock.max[1] - stock.min[1];
    let spread = w.high - w.low - 2. * JAMB - width;
    if spread < 0. {
        return Err(WallError::TooShort(w));
    }
    let count = 1 + (spread / (width - JAMB)).ceil() as usize;
    let (axis, across) = match w.axis {
        Axis::X => (Axis::Y, 1),
        Axis::Y => (Axis::X, 0),
    };
    let garage = plan.doors.iter().any(|d| {
        matches!(d.entrance, Entrance::Vehicle(_))
            && w.collinear(d.span)
            && (w.low == d.span.high || w.high == d.span.low)
    });
    let outward = (plan.garage.driveway.center()[across] - w.at).signum();
    let first = out.len();
    let driveway = [outward * (stock.length() * 0.5 + JAMB)];
    let offsets: &[f32] = if garage {
        &driveway
    } else {
        &[0., 0.65, -0.65]
    };
    for &offset in offsets {
        out.truncate(first);
        for i in 0..count {
            let depth = offset + offset.signum() * STAGGER * (i % 2) as f32;
            let position =
                w.low + JAMB + width * 0.5 + spread * i as f32 / (count - 1).max(1) as f32;
            // At a T junction the central post can line up exactly with
            // the end of a long divider. Keep both jambs fixed and use
            // only the spare overlap between adjacent internal posts.
            let step = spread / (count - 1).max(1) as f32;
            let slack = ((width - JAMB - step) * 0.5).clamp(0., 0.008);
            let shift = if i == 0 || i + 1 == count { 0. } else { slack };
            let panel = [0., shift, -shift]
                .into_iter()
                .map(|dx| stock.place(axis, w.at + depth, position + dx))
                .find(|p| {
                    let r = p.footprint();
                    !(garage && overlaps(r, plan.garage.floor))
                        && !plan.garage.bays.iter().any(|b| overlaps(r, b.floor))
                        && !passages.iter().any(|&(_, p)| overlaps(r, p))
                        && !out
                            .iter()
                            .any(|other| coincident_faces(r, other.footprint()))
                });
            let Some(panel) = panel else {
                break;
            };
            out.push(panel);
        }
        if out.len() == first + count {
            return Ok(());
        }
    }
    Err(WallError::NoClearReturn(w))
}

fn coincident_faces(a: Rect, b: Rect) -> bool {
    (0..2).any(|i| {
        let j = 1 - i;
        a.min[j] < b.max[j]
            && b.min[j] < a.max[j]
            && ((a.min[i] - b.min[i]).abs() < JAMB || (a.max[i] - b.max[i]).abs() < JAMB)
    })
}

/// Local placements relative to the finished floor. Spawn upright with no
/// ground snapping. Reject the whole proposal if an opening cannot stay clear.
pub fn panels(plan: &Plan) -> Result<Vec<Panel>, WallError> {
    if plan.walls.is_empty()
        || plan.walls.iter().any(|&s| !valid(s))
        || plan.doors.iter().any(|d| !valid(d.span))
    {
        return Err(WallError::InvalidGeometry);
    }
    let passages = plan
        .doors
        .iter()
        .map(|&d| Ok((d.entrance, passage(plan, d)?)))
        .collect::<Result<Vec<_>, WallError>>()?;
    let mut out = Vec::new();
    let mut short = Vec::new();
    for &w in &plan.walls {
        if w.high - w.low < STOCK[0].length() {
            short.push(w);
        } else {
            let first = out.len();
            straight(w, &mut out);
            for i in first..out.len() {
                if out[..i]
                    .iter()
                    .any(|other| coincident_faces(out[i].footprint(), other.footprint()))
                {
                    return Err(WallError::CoincidentFaces(w));
                }
            }
        }
    }
    for &(entrance, area) in &passages {
        if out.iter().any(|p| overlaps(area, p.footprint())) {
            return Err(WallError::BlockedDoor(entrance));
        }
    }
    for w in short {
        returns(plan, w, &passages, &mut out)?;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::super::{
        Attachment, Design, Drive, RoomDoor, Side,
        edit::{Edge, Layout, Placement, RoomChoice},
    };
    use super::*;

    fn check(plan: &Plan) -> Vec<Panel> {
        let pieces = panels(plan).unwrap();
        for (i, panel) in pieces.iter().enumerate() {
            assert_eq!(panel.at[2], 0.);
            assert!(panel.heading == 0. || panel.heading == 90.);
            assert!(STOCK.iter().any(|s| s.model == panel.model));
            for other in &pieces[..i] {
                assert!(
                    !coincident_faces(panel.footprint(), other.footprint()),
                    "coplanar faces: {panel:?} and {other:?}"
                );
            }
        }
        for &door in &plan.doors {
            let area = passage(plan, door).unwrap();
            assert!(
                pieces.iter().all(|p| !overlaps(area, p.footprint())),
                "{door:?}"
            );
        }

        // Project every intersecting footprint back onto each cut run. At
        // vehicle jambs check the continuous cross-section 3 cm outboard,
        // past the staggered ends of the returns.
        for &w in &plan.walls {
            let along = usize::from(w.axis == Axis::Y);
            let across = 1 - along;
            let mut at = w.at;
            if w.high - w.low < 1.5
                && plan
                    .doors
                    .iter()
                    .any(|d| matches!(d.entrance, Entrance::Vehicle(_)) && d.span.collinear(w))
            {
                at += (plan.garage.driveway.center()[across] - at).signum() * 0.03;
            }
            let mut spans: Vec<_> = pieces
                .iter()
                .map(Panel::footprint)
                .filter(|r| r.min[across] <= at && at <= r.max[across])
                .map(|r| (r.min[along], r.max[along]))
                .collect();
            spans.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut reached = w.low;
            for (lo, hi) in spans {
                if lo <= reached + 0.0031 {
                    reached = reached.max(hi);
                }
            }
            assert!(reached >= w.high - 0.0031, "gap at {reached} in {w:?}");
        }
        pieces
    }

    #[test]
    fn upright_rotation_preserves_the_measured_asymmetric_bounds() {
        let s = &STOCK[2];
        let x = s.place(Axis::X, 0., 0.);
        let y = s.place(Axis::Y, 0., 0.);
        assert_eq!(x.footprint().min, [-2.250249, -0.11010009]);
        assert_eq!(x.footprint().max, [2.2502651, 0.116904095]);
        assert_eq!(y.footprint().min, [-0.116904095, -2.250249]);
        assert_eq!(y.footprint().max, [0.11010009, 2.2502651]);
    }

    #[test]
    fn both_starters_cover_every_cut_run_and_leave_the_doors_open() {
        for d in [Design::default(), Design::guest_wing()] {
            let p = d.plan().unwrap();
            assert_eq!(check(&p), panels(&p).unwrap());
        }
    }

    #[test]
    fn long_exterior_runs_keep_the_jambs_without_a_redundant_end_panel() {
        for length in [24., 30., 36., 42.] {
            for axis in [Axis::X, Axis::Y] {
                let k = usize::from(axis == Axis::Y);
                let mut row = Vec::new();
                let wall = Span::new(axis, -20., -4., length - 4.);
                straight(wall, &mut row);
                assert_eq!(row.len(), (length / 6.) as usize);
                let start = row.first().unwrap().footprint().min[k];
                let end = row.last().unwrap().footprint().max[k];
                assert!((start - wall.low - JAMB).abs() < 1e-5);
                assert!((wall.high - end - JAMB).abs() < 1e-5);
                for pair in row.windows(2) {
                    let a = pair[0].footprint();
                    let b = pair[1].footprint();
                    assert!(!coincident_faces(a, b));
                    assert!((0.00049..=JAMB).contains(&(a.max[k] - b.min[k])));
                }
            }
        }
        check(
            &Layout::blank(40, 24, Design::default().garage)
                .plan()
                .unwrap(),
        );
    }

    #[test]
    fn short_jambs_on_a_three_metre_hand_drawn_room() {
        let d = Design::default();
        let mut l = Layout::blank(28, 18, d.garage);
        let mut room = d.plan().unwrap().rooms[0];
        room.floor = Rect::between([-8., 4.], [-5., 7.]);
        room.spec.door = RoomDoor::Single;
        l.rooms.push(Placement {
            room,
            door_edge: Edge::Right,
            offset_m: 0.5,
            choice: RoomChoice::default(),
        });
        let plan = l.plan().unwrap();
        assert!(plan.walls.contains(&Span::new(Axis::Y, -5., 6.75, 7.)));
        check(&plan);
    }

    #[test]
    fn driveway_returns_leave_all_bays_and_the_side_entrance_clear() {
        let mut g = Design::default().garage;
        for side in [Side::Left, Side::Right] {
            g.side = side;
            for attachment in [Attachment::Attached, Attachment::Detached] {
                g.attachment = attachment;
                for drive in [Drive::Front, Drive::OuterSide] {
                    g.drive = drive;
                    for bays in 2..=4 {
                        g.bays = bays;
                        let p = Layout::blank(28, 18, g).plan().unwrap();
                        let pieces = check(&p);
                        let vehicle = p
                            .doors
                            .iter()
                            .find(|d| d.entrance == Entrance::Vehicle(0))
                            .unwrap();
                        for width in [0.25, 0.5] {
                            assert!(
                                p.walls
                                    .iter()
                                    .any(|w| w.collinear(vehicle.span) && w.high - w.low == width)
                            );
                        }
                        for part in pieces.iter().filter(|q| {
                            q.model == STOCK[0].model && overlaps(q.footprint(), p.garage.driveway)
                        }) {
                            assert!(!overlaps(part.footprint(), p.garage.floor));
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn unsupported_piers_and_crossing_openings_reject_the_whole_plan() {
        let mut p = Layout::blank(28, 18, Design::default().garage)
            .plan()
            .unwrap();
        let duplicate = p
            .walls
            .iter()
            .copied()
            .find(|w| w.high - w.low > 6.)
            .unwrap();
        p.walls.push(duplicate);
        assert_eq!(panels(&p), Err(WallError::CoincidentFaces(duplicate)));
        p.walls.pop();
        let sliver = Span::new(Axis::X, 6., 0., 0.1);
        p.walls.push(sliver);
        assert_eq!(panels(&p), Err(WallError::TooShort(sliver)));
        p.walls.pop();
        let blocked = Span::new(Axis::X, 0., 0., 0.5);
        p.walls.push(blocked);
        assert_eq!(panels(&p), Err(WallError::NoClearReturn(blocked)));
        p.walls.pop();
        p.walls.push(Span::new(Axis::Y, 0., 0., 3.));
        assert_eq!(panels(&p), Err(WallError::BlockedDoor(p.doors[0].entrance)));
    }
}
