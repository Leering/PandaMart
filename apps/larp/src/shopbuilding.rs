//! Optional single-object buildings. The engine owns streamed assets.
//! A registration alone says nothing about whether a model has collision.
//! Try the shell in isolation before admitting anyone or adding furnishings.
use super::{Extra, PropState, Rooms, call, mm3, place, unplace};

type Point = [f32; 3];
type Entity = [u64; 2];

pub(super) struct Building {
    pub name: &'static str,
    pub min: Point,
    pub max: Point,
}

#[derive(Default, Debug, PartialEq)]
pub(super) enum State {
    #[default]
    New,
    Inspecting {
        deadline: u64,
    },
    Single(Entity),
    Parts,
}

pub(super) enum Action {
    Wait,
    Install { single: bool },
    Live,
}

impl Building {
    fn matches(&self, (min, max): (Point, Point)) -> bool {
        (0..3).all(|i| (min[i] - self.min[i]).abs() < 0.08 && (max[i] - self.max[i]).abs() < 0.08)
    }

    /// # Safety
    /// On the room maker thread, with valid native bindings. The supplied
    /// check tests the interior surfaces of the given instance only.
    pub unsafe fn prepare(
        &self,
        state: &mut State,
        image: usize,
        site: u32,
        origin: Point,
        heading: f32,
        rooms: &Rooms,
        now: u64,
        check: impl FnOnce(Entity) -> bool,
    ) -> Action {
        if *state == State::Parts {
            return Action::Live;
        }
        let model = mm3(self.name);
        let prop = || {
            rooms.props.iter().find(|p| {
                p.extra == Some(site)
                    && p.model == model
                    && p.at == origin
                    && p.until > now
                    && p.furniture.is_none()
            })
        };
        match *state {
            State::New => {
                let registered = [
                    super::IS_MODEL_IN_CDIMAGE,
                    super::IS_MODEL_AN_OBJECT,
                    super::MODEL_DIMENSIONS,
                    super::LOS_PROBE,
                    super::SHAPE_RESULT,
                ]
                .iter()
                .all(|&addr| image + addr != 0)
                    && unsafe {
                        call(image + super::IS_MODEL_IN_CDIMAGE, &[model])[0] & 255 != 0
                            && call(image + super::IS_MODEL_AN_OBJECT, &[model])[0] & 255 != 0
                    };
                if registered {
                    super::set_site_extras(
                        site,
                        vec![Extra {
                            model,
                            at: origin,
                            heading,
                            tilt: 0.,
                            nosnap: true,
                            ..Extra::PLAIN
                        }],
                    );
                    *state = State::Inspecting {
                        deadline: now.saturating_add(8000),
                    };
                    return Action::Wait;
                }
                tracing::info!(
                    "building: {} unavailable, assembling the site from parts",
                    self.name
                );
            }
            State::Inspecting { deadline } => {
                let candidate = prop();
                if let Some(p) =
                    candidate.filter(|p| p.state == PropState::Made && p.entity[0] != 0)
                {
                    if unsafe { super::measured_box(image, model, 500.) }
                        .is_some_and(|bounds| self.matches(bounds))
                        && check(p.entity)
                    {
                        *state = State::Single(p.entity);
                        tracing::info!("building: {} validated as one object", self.name);
                        return Action::Install { single: true };
                    }
                }
                if now < deadline && !candidate.is_some_and(|p| p.state == PropState::Failed) {
                    return Action::Wait;
                }
                tracing::warn!("building: {} failed validation, using parts", self.name);
            }
            State::Single(h) => {
                if prop().is_some_and(|p| p.state == PropState::Made && p.entity == h) {
                    return Action::Live;
                }
                // A streamed-out or replaced handle loses its certificate.
                // The caller replaces the entire site list on Install.
                tracing::warn!("building: {} streamed out, using parts", self.name);
            }
            State::Parts => return Action::Live,
        }
        *state = State::Parts;
        Action::Install { single: false }
    }
}

/// # Safety
/// On the room maker thread with the synchronous probe natives available.
/// Include glass. The road underneath, scenery and parked cars cannot stand
/// in for a missing floor or wall.
pub(super) unsafe fn contact(image: usize, a: Point, b: Point) -> Option<(Entity, Point)> {
    unsafe { strike(image, a, b) }.filter(|(id, _)| id[0] != 0)
}

/// The first thing between two points. The ground has no entity.
///
/// # Safety
/// As for `contact`.
pub(super) unsafe fn strike(image: usize, a: Point, b: Point) -> Option<(Entity, Point)> {
    let (a, b) = (place(a), place(b));
    let [mut hit, mut end, mut normal, mut ent] = [[0u64; 4]; 4];
    unsafe {
        let h = call(
            image + super::LOS_PROBE,
            &[a[0], a[1], b[0], b[1], 17, 0, 0, 0],
        )[0];
        let status = call(
            image + super::SHAPE_RESULT,
            &[
                h,
                hit.as_mut_ptr() as u64,
                end.as_mut_ptr() as u64,
                normal.as_mut_ptr() as u64,
                ent.as_mut_ptr() as u64,
                0,
            ],
        )[0] as u32;
        (status == 2 && hit[0] & 255 != 0).then(|| ([ent[0], ent[1]], unplace(&end)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reject_wrong_origin_even_if_the_box_size_matches() {
        let b = Building {
            name: "test",
            min: [-12., -10., -1.],
            max: [12., 10., 3.],
        };
        assert!(b.matches((b.min, b.max)));
        assert!(!b.matches(([-12., -10., 0.], [12., 10., 4.])));
        assert!(!b.matches((b.min, [12., f32::NAN, 3.])));
    }
}
