//! One transform for the architect's paper drawing, cutaway and finished model.
//! Draw parts are in world metres. The caller supplies the drawing plane just
//! above the tabletop and intersects the pointer with that plane for picking.
use super::{Axis, Entrance, Finish, Plan, Rect, RoomId, RoomSpec, Span, WALL_HEIGHT};

const MARGIN_M: f32 = 0.12;
const CUT_HEIGHT_M: f32 = 1.;
type Point = [f32; 3];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Paper,
    Cutaway,
    Model,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Floor {
    Hall(Finish),
    Room(RoomId, RoomSpec),
    Bay(u8),
    Aisle,
    Driveway,
    Path,
}

/// Draw floor quads first, then strokes over them. Wall and lintel quads
/// are double-sided. Door strokes mark thresholds, including open arches.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Part {
    Floor(Floor, [Point; 4]),
    WallLine([Point; 2]),
    Wall([Point; 4]),
    Door(Entrance, [Point; 2]),
    Lintel(Entrance, [Point; 4]),
    Roof([Point; 3]),
}

pub struct Table<'a> {
    plan: &'a Plan,
    center: Point,
    sin: f32,
    cos: f32,
    scale: f32,
}

impl<'a> Table<'a> {
    /// Width runs to the visitor's right. Depth runs away from them towards
    /// the garden, along +Y at zero yaw and -X at 90 degrees.
    pub fn fit(plan: &'a Plan, center: Point, yaw_degrees: f32, size_m: [f32; 2]) -> Option<Self> {
        let bounds = plan.bounds;
        let ratios = [0, 1].map(|i| (size_m[i] - 2. * MARGIN_M) / (bounds.max[i] - bounds.min[i]));
        if !center.into_iter().all(f32::is_finite)
            || !yaw_degrees.is_finite()
            || !ratios.iter().all(|&r| r.is_finite() && r > 0.)
        {
            return None;
        }
        let (sin, cos) = yaw_degrees.to_radians().sin_cos();
        Some(Self {
            plan,
            center,
            sin,
            cos,
            scale: ratios[0].min(ratios[1]),
        })
    }

    pub fn world(&self, [x, y, z]: Point) -> Point {
        let [cx, cy] = self.plan.bounds.center();
        let (dx, dy) = ((x - cx) * self.scale, (y - cy) * self.scale);
        [
            self.center[0] + (dx * self.cos - dy * self.sin),
            self.center[1] + (dx * self.sin + dy * self.cos),
            self.center[2] + z * self.scale,
        ]
    }

    /// Inverse in plan metres. Leave snapping to the editor.
    pub fn local(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        let [cx, cy] = self.plan.bounds.center();
        let (dx, dy) = (x - self.center[0], y - self.center[1]);
        [
            cx + (dx * self.cos + dy * self.sin) / self.scale,
            cy + (dy * self.cos - dx * self.sin) / self.scale,
        ]
    }

    fn floors(&self) -> impl Iterator<Item = (Floor, Rect)> {
        let p = self.plan;
        let g = &p.garage;
        let halls = p
            .halls
            .iter()
            .map(move |&r| (Floor::Hall(p.hall_finish), r));
        let rooms = p.rooms.iter().map(|r| (Floor::Room(r.id, r.spec), r.floor));
        let bays = g
            .bays
            .iter()
            .enumerate()
            .map(|(i, b)| (Floor::Bay(i as u8), b.floor));
        halls
            .chain(rooms)
            .chain(bays)
            .chain([(Floor::Aisle, g.aisle), (Floor::Driveway, g.driveway)])
            .chain(g.path.map(|r| (Floor::Path, r)))
    }

    pub fn pick(&self, world_xy: [f32; 2]) -> Option<Floor> {
        let p = self.local(world_xy);
        self.floors().find_map(|(floor, r)| {
            (0..2)
                .all(|i| r.min[i] <= p[i] && p[i] < r.max[i])
                .then_some(floor)
        })
    }

    fn line(&self, s: Span, z: f32) -> [Point; 2] {
        [s.low, s.high].map(|t| match s.axis {
            Axis::X => self.world([t, s.at, z]),
            Axis::Y => self.world([s.at, t, z]),
        })
    }

    fn panel(&self, span: Span, bottom: f32, top: f32) -> [Point; 4] {
        let [a, b] = self.line(span, bottom);
        let [d, c] = self.line(span, top);
        [a, b, c, d]
    }

    pub fn parts(&self, view: View) -> Vec<Part> {
        let mut parts = Vec::new();
        for (floor, r) in self.floors() {
            let [x, y] = r.min;
            let [u, v] = r.max;
            let corners = [[x, y, 0.], [u, y, 0.], [u, v, 0.], [x, v, 0.]];
            parts.push(Part::Floor(floor, corners.map(|p| self.world(p))));
        }
        let height = match view {
            View::Paper => 0.,
            View::Cutaway => CUT_HEIGHT_M,
            View::Model => WALL_HEIGHT,
        };
        for &wall in &self.plan.walls {
            parts.push(if view == View::Paper {
                Part::WallLine(self.line(wall, 0.))
            } else {
                Part::Wall(self.panel(wall, 0., height))
            });
        }
        for d in &self.plan.doors {
            parts.push(Part::Door(d.entrance, self.line(d.span, 0.)));
            if d.height < height {
                parts.push(Part::Lintel(
                    d.entrance,
                    self.panel(d.span, d.height, height),
                ));
            }
        }
        if view == View::Model {
            for face in &self.plan.roof {
                parts.push(Part::Roof(face.map(|p| self.world(p))));
            }
        }
        parts
    }
}

#[cfg(test)]
mod tests {
    use super::super::{
        Design, GarageSpec, Room, Side,
        edit::{Edge, Layout, Placement, RoomChoice},
    };
    use super::*;

    // Two joined tables in the design office.
    const SIZE: [f32; 2] = [3.642, 2.672];

    fn plans() -> [Plan; 3] {
        let first = Design::default().plan().unwrap();
        let second = Design::guest_wing();
        // A deep site, with an off-centre front door, side opening and eight
        // detached bays. This one needs to fit by depth instead of width.
        let garage = GarageSpec {
            side: Side::Right,
            bays: 8,
            ..second.garage
        };
        let mut custom = Layout::blank(20, 58, garage);
        custom.front_x = 4.;
        custom.rooms.push(Placement {
            room: Room {
                floor: Rect::between([1., 8.], [8., 15.]),
                ..first.rooms[0]
            },
            door_edge: Edge::Left,
            offset_m: 0.25,
            choice: RoomChoice::default(),
        });
        [first, second.plan().unwrap(), custom.plan().unwrap()]
    }

    #[test]
    fn whole_site_fits_with_a_border_and_one_scale_for_all_axes() {
        for p in plans() {
            let t = Table::fit(&p, [0.; 3], 0., SIZE).unwrap();
            let [x, y] = p.bounds.max;
            let corner = t.world([x, y, 0.]);
            let limit = SIZE.map(|s| s * 0.5 - MARGIN_M);
            assert!((0..2).any(|i| (corner[i] - limit[i]).abs() < 1e-5));
            let [cx, cy] = p.bounds.center();
            assert_eq!(t.world([cx + 1., cy + 1., 1.]), [t.scale; 3]);
            for view in [View::Paper, View::Cutaway, View::Model] {
                for part in &t.parts(view) {
                    let points: &[Point] = match part {
                        Part::Floor(_, q) | Part::Wall(q) | Part::Lintel(_, q) => q,
                        Part::Door(_, l) | Part::WallLine(l) => l,
                        Part::Roof(face) => face,
                    };
                    for v in points {
                        assert!((0..2).all(|i| v[i].abs() <= limit[i] + 1e-5));
                        match view {
                            View::Paper => assert_eq!(v[2], 0.),
                            View::Cutaway => assert!(v[2] <= CUT_HEIGHT_M * t.scale),
                            View::Model => assert!(v[2] >= 0.),
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn rotated_taps_recover_real_rooms_and_bays() {
        let origin = [1450., -2230., 43.];
        for p in plans() {
            for yaw in [0., 37., 90.] {
                let t = Table::fit(&p, origin, yaw, SIZE).unwrap();
                let check = |r: Rect, floor| {
                    let [x, y] = r.center();
                    let [a, b, z] = t.world([x, y, 0.]);
                    assert_eq!(z, origin[2]);
                    assert_eq!(t.pick([a, b]), Some(floor));
                    let [u, v] = t.local([a, b]);
                    assert!((u - x).abs() < 0.01 && (v - y).abs() < 0.01);
                };
                for r in &p.rooms {
                    check(r.floor, Floor::Room(r.id, r.spec));
                }
                for (i, b) in p.garage.bays.iter().enumerate() {
                    check(b.floor, Floor::Bay(i as u8));
                }
                check(p.garage.aisle, Floor::Aisle);
                check(p.garage.driveway, Floor::Driveway);
                if let Some(path) = p.garage.path {
                    check(path, Floor::Path);
                }
                assert_eq!(t.pick([origin[0] + 3., origin[1]]), None);
                if yaw == 90. {
                    let front = t.world([0., 0., 0.]);
                    let garden = t.world([0., p.house.max[1], 0.]);
                    assert!(front[0] > garden[0]);
                    assert!(t.world([1., 0., 0.])[1] > front[1]);
                }
            }
        }
    }

    #[test]
    fn all_views_keep_doorways_clear_and_only_the_model_closes_the_roof() {
        for p in plans() {
            let t = Table::fit(&p, [0.; 3], 0., SIZE).unwrap();
            for view in [View::Paper, View::Cutaway, View::Model] {
                let parts = t.parts(view);
                let mut walls = Vec::new();
                let mut roof = Vec::new();
                for &part in &parts {
                    match part {
                        Part::WallLine(line) => {
                            assert_eq!(view, View::Paper);
                            walls.push(line);
                        }
                        Part::Wall([a, b, c, _]) => {
                            let height = if view == View::Cutaway {
                                CUT_HEIGHT_M
                            } else {
                                WALL_HEIGHT
                            };
                            assert_eq!(c[2], height * t.scale);
                            walls.push([a, b]);
                        }
                        Part::Roof(face) => roof.push(face),
                        _ => {}
                    }
                }
                assert_eq!(walls.len(), p.walls.len());
                for d in &p.doors {
                    let [x, y] = d.span.center();
                    let mid = t.world([x, y, 0.]);
                    assert!(
                        !walls
                            .iter()
                            .any(|[a, b]| (0..2).all(|i| a[i] <= mid[i] && mid[i] <= b[i]))
                    );
                    let line = t.line(d.span, 0.);
                    assert!(parts.contains(&Part::Door(d.entrance, line)));
                    let lintel = parts.iter().find_map(|part| match part {
                        Part::Lintel(e, q) if *e == d.entrance => Some(q),
                        _ => None,
                    });
                    if view == View::Model && d.height < WALL_HEIGHT {
                        let [a, b, c, _] = *lintel.unwrap();
                        assert_eq!([a, b], t.line(d.span, d.height));
                        assert_eq!(c[2], WALL_HEIGHT * t.scale);
                    } else {
                        assert!(lintel.is_none());
                    }
                }
                if view == View::Model {
                    assert!(
                        roof.into_iter()
                            .eq(p.roof.iter().map(|f| f.map(|v| t.world(v))))
                    );
                } else {
                    assert!(roof.is_empty());
                }
            }
        }
    }

    #[test]
    fn unusable_surface_or_pose_is_rejected() {
        let p = Design::default().plan().unwrap();
        for size in [[2. * MARGIN_M, 1.], [3., -1.], [f32::NAN, 2.]] {
            assert!(Table::fit(&p, [0.; 3], 0., size).is_none());
        }
        assert!(Table::fit(&p, [f32::INFINITY; 3], 0., SIZE).is_none());
        assert!(Table::fit(&p, [0.; 3], f32::NAN, SIZE).is_none());
    }
}
