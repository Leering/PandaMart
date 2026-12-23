//! Where a house stands, and the turn from its drawing to the ground there.
//! Every builder and every check works in the drawn frame, as if the house
//! stood on the survey site. Pieces, rays and lamps pass through here once.
use super::super::{Prop, Role, furnitureplan as catalog};
use super::drive::Drive;
use super::sheet::{self, Stone};
use super::{Extra, ORIGIN, facade, finish, luxe, mm3, refit, rooms, ship, tread};

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Site {
    /// Middle of the front wall at the ground floor.
    pub floor: [f32; 3],
    /// Degrees from the drawn front to the street.
    pub yaw: f32,
    /// Height of the ground in front of the entrance.
    pub street_z: f32,
    /// What the ground in front of the garage allows.
    pub drive: Drive,
}

impl Site {
    /// Test field above open terrain, 8.9 m over the ground at the door.
    pub const SURVEY: Self = Self {
        floor: ORIGIN,
        yaw: 0.,
        street_z: 108.1,
        drive: Drive::Unknown,
    };

    /// How far the entrance steps have to come down.
    pub fn drop(&self) -> f32 {
        self.floor[2] - self.street_z
    }
}

/// A house on its site. A mirrored one was laid out with left and right
/// exchanged and is exchanged back here.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Stand {
    pub site: Site,
    pub mirrored: bool,
}

impl Stand {
    fn drawn_in_place(&self) -> bool {
        self.site.floor == ORIGIN && self.site.yaw == 0. && !self.mirrored
    }

    /// Drawn frame to the world.
    pub fn point(&self, p: [f32; 3]) -> [f32; 3] {
        // Keep the survey site exact. The sum below would round again.
        if self.drawn_in_place() {
            return p;
        }
        let mut d: [f32; 3] = std::array::from_fn(|i| p[i] - ORIGIN[i]);
        if self.mirrored {
            d[0] = -d[0];
        }
        let (s, c) = self.site.yaw.to_radians().sin_cos();
        let [x, y, z] = self.site.floor;
        [x + c * d[0] - s * d[1], y + s * d[0] + c * d[1], z + d[2]]
    }

    /// A point of a model of the house, seen from the origin of the house with
    /// left and right as they stand, in the world.
    pub fn built(&self, [x, y, z]: [f32; 3]) -> [f32; 3] {
        let (s, c) = self.site.yaw.to_radians().sin_cos();
        let [at_x, at_y, floor] = self.site.floor;
        [at_x + c * x - s * y, at_y + s * x + c * y, floor + z]
    }

    /// The world back to the drawn frame.
    pub fn drawn(&self, p: [f32; 3]) -> [f32; 3] {
        if self.drawn_in_place() {
            return p;
        }
        let d = self.unturned(std::array::from_fn(|i| p[i] - self.site.floor[i]));
        std::array::from_fn(|i| d[i] + ORIGIN[i])
    }

    fn unturned(&self, [x, y, z]: [f32; 3]) -> [f32; 3] {
        let (s, c) = self.site.yaw.to_radians().sin_cos();
        let u = c * x + s * y;
        [if self.mirrored { -u } else { u }, c * y - s * x, z]
    }

    /// The explicit pose of a drawn piece in the world.
    pub fn piece(&self, p: &Extra) -> Extra {
        let mut out = super::explicit(p);
        if self.drawn_in_place() {
            return out;
        }
        out.at = self.point(p.at);
        if self.mirrored {
            // A real object cannot be reflected. Turn it so that its front
            // still faces the same way, then shift it by its own offset.
            let shift = if let Some(p) = ship::mirrored(&out) {
                out = p;
                [0.; 3]
            } else if let Some(length) = leaf_middle(p.model) {
                // End for end. The long edge with the lip stays where it is.
                // The game does not turn a piece with both a tilt and a pitch
                // as `turned` does. The roof and the floors of a house with
                // its garage on the left lay beside it in HomeScout
                // 20261222-002049-917. A heading and one of the two always agree.
                if out.pitch == 0. {
                    out.heading = 180. - out.heading;
                    out.tilt = (180. - out.tilt).rem_euclid(360.);
                } else {
                    out.heading = -out.heading;
                    out.pitch = 180. - out.pitch;
                    if out.pitch > 180. {
                        out.pitch -= 360.;
                    }
                    out.tilt = -out.tilt;
                }
                turned([0., 0., -2. * length * out.scale], &out)
            } else if p.model == mm3(sheet::DOOR) {
                // Its hinge stays where it is, and both its sides are alike.
                out.heading = 180. - out.heading;
                [0.; 3]
            } else {
                out.heading = -out.heading;
                out.pitch = -out.pitch;
                turned([-2. * middle(p.model) * out.scale, 0., 0.], &out)
            };
            let (s, c) = self.site.yaw.to_radians().sin_cos();
            out.at[0] += c * shift[0] - s * shift[1];
            out.at[1] += s * shift[0] + c * shift[1];
            out.at[2] += shift[2];
        }
        out.heading = (out.heading + self.site.yaw).rem_euclid(360.);
        out
    }
}

/// `v` in the frame of a piece, as a step in the drawing.
pub(super) fn turned([x, y, z]: [f32; 3], p: &Extra) -> [f32; 3] {
    let (s, c) = p.tilt.to_radians().sin_cos();
    let (y, z) = (c * y - s * z, s * y + c * z);
    let (s, c) = p.pitch.to_radians().sin_cos();
    let (x, z) = (c * x + s * z, c * z - s * x);
    let (s, c) = p.heading.to_radians().sin_cos();
    [c * x - s * y, s * x + c * y, z]
}

/// The polished stone looks along its local X, and everything else that has
/// a front along Y, or up. Middle of the stone's length at natural size.
fn leaf_middle(model: u64) -> Option<f32> {
    let mut leaves = Stone::ALL.into_iter().filter(|s| s.across() == 0);
    if let Some(stone) = leaves.find(|s| model == mm3(s.model())) {
        let [a, b] = stone.bounds();
        Some((a[2] + b[2]) * 0.5)
    } else if model == mm3(finish::MODEL) {
        Some((-1.68408 + 1.26611) * 0.5)
    } else if model == mm3(tread::MODEL) {
        Some((-0.001404 + 2.958434) * 0.5)
    } else {
        None
    }
}

/// Middle of the box in the model's own X, at natural size.
fn middle(model: u64) -> f32 {
    let half = |[a, b]: [f32; 2]| (a + b) * 0.5;
    if model == mm3(luxe::GLASS) {
        half([0., 2.13672])
    } else if let Some(stone) = Stone::ALL.into_iter().find(|s| model == mm3(s.model())) {
        let [a, b] = stone.bounds();
        half([a[0], b[0]])
    } else if model == mm3(refit::WEAVE) {
        half([refit::WEAVE_MIN[0], refit::WEAVE_MAX[0]])
    } else if model == mm3(super::projector::MODEL) {
        half([super::projector::MIN[0], super::projector::MAX[0]])
    } else if let Some((_, [lo, hi])) = ship::loaded(model) {
        half([lo[0], hi[0]])
    } else if let Some(m) = rooms::box_of(model) {
        half([m.min[0], m.max[0]])
    } else if let Some(kind) = catalog::kind_of(model) {
        let corners = catalog::footprint(catalog::Placement {
            kind,
            x: 0.,
            y: 0.,
            heading: 0.,
        });
        half([corners[0][0], corners[2][0]])
    } else {
        // The partitions, the marble slab and the tank are centred to 1 mm.
        0.
    }
}

/// The pieces asked for, each with the drawn piece it came from.
#[derive(Default)]
pub(super) struct Staged {
    stand: Option<Stand>,
    parts: Vec<(Extra, Extra)>,
    /// The drawn pieces of the furniture sets.
    loose: Vec<Extra>,
}

impl Staged {
    pub fn new(stand: Stand, pieces: &[Extra], sets: &[&[Extra]]) -> Self {
        let mut parts: Vec<_> = pieces.iter().map(|p| (stand.piece(p), *p)).collect();
        // The chair stands beside the drawers of its desk, which stay on the
        // right-hand side. Turn such a set as one body about the chair.
        for set in sets.iter().filter(|_| stand.mirrored) {
            let Some(chair) = set.get(1).filter(|_| {
                let kind = |p: &Extra| catalog::kind_of(p.model);
                kind(&set[0]) == Some(super::furnish::DESK)
            }) else {
                continue;
            };
            let turn = Stand {
                site: Site {
                    floor: stand.point(chair.at),
                    yaw: stand.site.yaw - 2. * set[0].heading,
                    ..stand.site
                },
                mirrored: false,
            };
            for (asked, drawn) in &mut parts {
                if set.contains(drawn) {
                    let from = std::array::from_fn(|i| drawn.at[i] - chair.at[i] + ORIGIN[i]);
                    asked.at = turn.point(from);
                    asked.heading = (drawn.heading + turn.site.yaw).rem_euclid(360.);
                }
            }
        }
        Self {
            stand: Some(stand),
            parts,
            loose: sets.concat(),
        }
    }

    /// Asks for these before all others. They are in the world already and no
    /// piece of the drawing.
    pub fn first(&mut self, floors: impl IntoIterator<Item = Extra>) {
        self.parts.splice(..0, floors.into_iter().map(|p| (p, p)));
    }

    fn part(&self, p: &Prop) -> Option<usize> {
        self.parts
            .iter()
            .position(|(asked, _)| asked.model == p.model && asked.at == p.at)
    }

    /// Whether the house is whole without an object: a piece of a set, a rug
    /// or a lamp. Panels of the wall's own models are part of the house, also
    /// in a set. So is anything solid from outside the sets.
    pub fn furniture(&self, p: &Prop) -> bool {
        let built = facade::loaded(p.model).is_some();
        self.part(p).is_some_and(|i| {
            let (asked, drawn) = &self.parts[i];
            let free = !asked.collision || self.loose.contains(drawn);
            asked.role == Role::Plain && !built && free
        })
    }

    /// No longer asks for an object. Returns its piece of the drawing.
    pub fn remove(&mut self, p: &Prop) -> Option<Extra> {
        let i = self.part(p)?;
        Some(self.parts.remove(i).1)
    }

    pub fn asked(&self) -> Vec<Extra> {
        self.parts.iter().map(|p| p.0).collect()
    }

    pub fn stand(&self) -> Stand {
        self.stand.unwrap_or(Stand {
            site: Site::SURVEY,
            mirrored: false,
        })
    }

    /// A piece of the drawing as it was asked for.
    pub fn asked_as(&self, piece: &Extra) -> Option<Extra> {
        self.parts
            .iter()
            .find(|(_, drawn)| drawn == piece)
            .map(|(asked, _)| *asked)
    }

    /// The live objects as the drawing has them, for the survey. An object
    /// which was never asked for stays as it is and fits nothing.
    pub fn seen(&self, props: &[Prop]) -> Vec<Prop> {
        props
            .iter()
            .filter(|p| p.extra == Some(super::KEY))
            .map(|p| {
                let drawn = self
                    .parts
                    .iter()
                    .find(|(asked, _)| asked.model == p.model && asked.at == p.at)
                    .filter(|(asked, _)| {
                        asked.heading == p.heading
                            && asked.tilt == p.tilt
                            && asked.pitch == p.pitch
                            && asked.scale == p.scale
                    })
                    .map(|(_, drawn)| *drawn);
                let mut q = Prop::new(p.model, p.at, p.heading, p.nosnap, p.room, p.until, p.since);
                q.dress(&Extra {
                    tilt: p.tilt,
                    ..Extra::PLAIN
                });
                if let Some(d) = drawn {
                    // A mirrored house takes the other hand of the stairs.
                    q.model = d.model;
                    q.at = d.at;
                    q.heading = d.heading;
                    q.dress(&d);
                }
                q.entity = p.entity;
                q.extra = p.extra;
                q.state = p.state;
                q
            })
            .collect()
    }

    /// A measured pivot in the drawn frame. A mirrored object has its pivot
    /// at its other end, so compare it with the place it was asked for.
    pub fn settled(&self, props: &[Prop], entity: [u64; 2], at: [f32; 3]) -> [f32; 3] {
        let stand = self.stand();
        if stand.drawn_in_place() {
            return at;
        }
        let part = props.iter().find(|p| p.entity == entity).and_then(|p| {
            self.parts
                .iter()
                .find(|(asked, _)| asked.model == p.model && asked.at == p.at)
        });
        let Some((asked, drawn)) = part else {
            return [f32::NAN; 3];
        };
        let off = stand.unturned(std::array::from_fn(|i| at[i] - asked.at[i]));
        std::array::from_fn(|i| drawn.at[i] + off[i])
    }
}

/// How the maker treats a piece, from what the builder gave it.
pub(super) fn role(p: &Extra) -> Role {
    if sheet::Pane::ALL.iter().any(|g| p.model == mm3(g.model())) {
        Role::Glass
    } else if p.collision && super::is_structure(p) {
        Role::Structure
    } else {
        p.role
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::PropState;
    use super::super::house::tests::{GAME, control};
    use super::super::{KEY, facade, house, property::leaving};
    use super::*;

    fn survey(site: Site, mirrored: bool) -> Stand {
        Stand { site, mirrored }
    }

    fn sites() -> [Site; 4] {
        [37., 90., -145., 180.].map(|yaw| Site {
            floor: [812.25, -1440.5, 23.75],
            yaw,
            street_z: 22.9,
            drive: Drive::Unknown,
        })
    }

    fn built() -> house::House {
        house::resolve(&control(), house::Choices::surveyed(), Site::SURVEY, GAME).unwrap()
    }

    #[test]
    fn a_turned_house_keeps_every_piece_in_its_place() {
        let h = built();
        let flat = survey(Site::SURVEY, false);
        let first: Vec<_> = h.shell.pieces.iter().map(|p| flat.piece(p)).collect();
        for site in sites() {
            let stand = survey(site, false);
            let now: Vec<_> = h.shell.pieces.iter().map(|p| stand.piece(p)).collect();
            let anchor = (first[0], now[0]);
            let (s, c) = site.yaw.to_radians().sin_cos();
            for (a, b) in first.iter().zip(&now) {
                assert_eq!(
                    (a.model, a.tilt, a.pitch, a.scale, a.collision, a.role),
                    (b.model, b.tilt, b.pitch, b.scale, b.collision, b.role)
                );
                // The same step from the first piece, turned with the house.
                let [x, y, z]: [f32; 3] = std::array::from_fn(|i| a.at[i] - anchor.0.at[i]);
                let step = [c * x - s * y, s * x + c * y, z];
                for i in 0..3 {
                    assert!((b.at[i] - anchor.1.at[i] - step[i]).abs() < 0.002);
                }
                let turn = (b.heading - a.heading - site.yaw).rem_euclid(360.);
                assert!(turn.min(360. - turn) < 0.001, "{turn}");
                let back = stand.drawn(stand.point(a.at));
                assert!((0..3).all(|i| (back[i] - a.at[i]).abs() < 0.002));
            }
        }
    }

    #[test]
    fn a_mirrored_house_fills_the_reflected_space() {
        let h = built();
        let stand = survey(Site::SURVEY, true);
        let mut checked = 0;
        for p in &h.shell.pieces {
            let e = stand.piece(p);
            assert_eq!(super::super::explicit(p).scale, e.scale);
            assert!(e.tilt == 0. || e.pitch == 0., "{p:?}");
            assert_eq!(super::super::explicit(p).collision, e.collision);
            let Some((_, [a, b])) = facade::bounds(p) else {
                continue;
            };
            let (_, [c, d]) = facade::around_pose(&e).unwrap();
            for (now, was) in [
                (c[0], -b[0]),
                (d[0], -a[0]),
                (c[1], a[1]),
                (d[1], b[1]),
                (c[2], a[2]),
                (d[2], b[2]),
            ] {
                // The partitions are 4 mm off centre through their thickness
                // and the marble slab 1 mm along it.
                assert!((now - was).abs() < 0.0045, "{p:?} {now} {was}");
            }
            checked += 1;
        }
        // Every object of the finished shell has a box, and all of them were
        // compared. Of the furniture only some have one. With room for nothing
        // else the house is its shell alone.
        let shell = h.features[0].objects;
        let alone = leaving(shell as i32);
        let bare = house::resolve(&control(), house::Choices::surveyed(), Site::SURVEY, alone);
        let bare = bare.unwrap().shell.pieces;
        let open: Vec<_> = bare
            .iter()
            .filter(|p| facade::bounds(p).is_none())
            .collect();
        assert!(open.is_empty(), "{} without a box: {open:?}", open.len());
        assert_eq!(bare.len(), shell);
        assert!(checked >= shell && shell > 0, "{checked} of {shell}");
    }

    #[test]
    fn the_survey_reads_the_drawing_on_any_site() {
        let h = built();
        let sets: Vec<Vec<_>> = h
            .shell
            .furnishings
            .iter()
            .map(|s| s.iter().map(|f| f.prop).collect())
            .collect();
        let sets: Vec<_> = sets.iter().map(Vec::as_slice).collect();
        for site in sites().into_iter().chain([Site::SURVEY]) {
            for mirrored in [false, true] {
                let staged = Staged::new(survey(site, mirrored), &h.shell.pieces, &sets);
                let props: Vec<_> = staged
                    .asked()
                    .iter()
                    .enumerate()
                    .map(|(i, e)| {
                        let mut p = Prop::new(e.model, e.at, e.heading, true, None, 900, 0);
                        p.dress(e);
                        p.entity = [i as u64 + 1, 5];
                        p.extra = Some(KEY);
                        p.state = PropState::Made;
                        p
                    })
                    .collect();
                let seen = staged.seen(&props);
                assert!(
                    super::super::assembly_owners(&h.shell.pieces, &seen, 5, h.shell.pieces.len())
                        .is_some()
                );
                for (p, q) in props.iter().zip(&h.shell.pieces) {
                    let at = staged.settled(&props, p.entity, p.at);
                    assert!(super::super::super::dist(at, q.at) < 0.001);
                    let mut moved = p.at;
                    moved[2] -= 0.05;
                    let at = staged.settled(&props, p.entity, moved);
                    assert!((q.at[2] - at[2] - 0.05).abs() < 0.001);
                }
                // A piece turned by something else is no longer ours.
                let mut wrong = props;
                wrong[7].heading += 1.;
                let seen = staged.seen(&wrong);
                assert!(
                    super::super::assembly_owners(&h.shell.pieces, &seen, 5, h.shell.pieces.len())
                        .is_none()
                );
            }
        }
    }
}
