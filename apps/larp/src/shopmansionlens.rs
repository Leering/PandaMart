//! Where the camera of the game is while a player climbs the stairs of a test
//! house. It follows him at a distance, and a ceiling which only shows does not
//! stop it. The log says for every walk how long it was between the ceiling and
//! the floor above, or inside a wall.
use super::super::mansionplan::{Rect, shaft::Shaft};
use super::site::{self, Stand};
use super::{Extra, ORIGIN, WALL_HEIGHT, facade, mm3, ship, well};
use crate::modaddr::{Addr, vise};

const CAMERA: Addr = vise::CAMERA::GET_GAMEPLAY_CAM_COORD;
/// A player who is this far away has left the house.
const AWAY: f32 = 60.;
/// His own place over the floor he stands on.
const HIP: f32 = 1.05;

type Box3 = [[f32; 3]; 2];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Place {
    Free,
    /// Over the ceiling of this storey, counted from 1, and under the floor
    /// above it.
    Hollow(usize),
    /// Inside a piece of this model.
    Inside(u64),
}

impl std::fmt::Display for Place {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Free => f.write_str("free"),
            Self::Hollow(level) => write!(f, "between the ceiling of level {level} and the floor"),
            Self::Inside(model) => write!(f, "inside {model:016x}"),
        }
    }
}

/// One walk, in milliseconds.
#[derive(Clone, PartialEq, Default, Debug)]
struct Tally {
    leg: String,
    stairs: u64,
    hollow: u64,
    inside: u64,
    furthest: f32,
}

impl Tally {
    fn line(&self) -> String {
        let [stairs, hollow, inside] =
            [self.stairs, self.hollow, self.inside].map(|ms| ms as f32 / 1000.);
        format!(
            "camera on the walk {}: {hollow:.2} s between ceiling and floor, {inside:.2} s inside a piece, {stairs:.2} s of the walk on the stairs, at most {:.2} m from the player",
            self.leg, self.furthest
        )
    }
}

pub(super) struct Lens {
    stand: Stand,
    pieces: Vec<Extra>,
    /// Space between a ceiling and the floor above it, and the opening for the
    /// stairs in it.
    hollows: Vec<(Box3, Option<Rect>)>,
    leg: Option<Tally>,
    last: u64,
}

impl Lens {
    pub fn new(
        stand: Stand,
        pieces: &[Extra],
        shafts: &[Shaft],
        house: Rect,
        levels: usize,
    ) -> Self {
        let hollows = (1..levels).filter_map(|level| {
            let space = well::Floor::find(pieces, level, house)?.hollow();
            let open = shafts.get(level - 1).map(|s| well::opening(*s));
            Some((space, open))
        });
        Self {
            stand,
            hollows: hollows.collect(),
            // The box of a flight is mostly air.
            pieces: (pieces.iter())
                .filter(|p| !ship::MODELS.iter().any(|m| p.model == mm3(m)))
                .map(super::explicit)
                .collect(),
            leg: None,
            last: 0,
        }
    }

    /// A place in the world, in metres of the drawing.
    fn home(&self, at: [f32; 3]) -> [f32; 3] {
        let p = self.stand.drawn(at);
        std::array::from_fn(|i| p[i] - ORIGIN[i])
    }

    fn place(&self, at: [f32; 3]) -> Place {
        let p = self.home(at);
        let on = |r: &Rect| (0..2).all(|i| r.min[i] < p[i] && p[i] < r.max[i]);
        for (level, ([a, b], open)) in self.hollows.iter().enumerate() {
            let within = (0..3).all(|i| a[i] < p[i] && p[i] < b[i]);
            if within && !open.as_ref().is_some_and(on) {
                return Place::Hollow(level + 1);
            }
        }
        let holds = |e: &&Extra| {
            let Some((_, [lo, hi])) = facade::loaded(e.model) else {
                return false;
            };
            // Back into the frame of the model.
            let d: [f32; 3] = std::array::from_fn(|i| p[i] + ORIGIN[i] - e.at[i]);
            (0..3).all(|i| {
                let way = site::turned(std::array::from_fn(|j| f32::from(i == j)), e);
                let v = (0..3).map(|j| way[j] * d[j]).sum::<f32>() / e.scale;
                lo[i] < v && v < hi[i]
            })
        };
        match self.pieces.iter().find(holds) {
            Some(e) => Place::Inside(e.model),
            None => Place::Free,
        }
    }

    /// The next walk begins. Returns what the last one was like.
    pub fn next(&mut self, name: &str) -> Option<String> {
        let new = Tally {
            leg: name.to_owned(),
            ..Tally::default()
        };
        Some(self.leg.replace(new)?.line())
    }

    /// Where the camera is now, for the log, and at the end of the last walk
    /// what that was like.
    fn sample(&mut self, camera: [f32; 3], player: [f32; 3], now: u64) -> Option<String> {
        let since = now.saturating_sub(std::mem::replace(&mut self.last, now));
        let me = self.home(player);
        if !me.iter().all(|v| v.abs() < AWAY) {
            return Some(self.leg.take()?.line());
        }
        let place = self.place(camera);
        let apart = super::super::dist(camera, player);
        let leg = self.leg.as_mut()?;
        // The time since the last sample. A longer one is no walk.
        let since = if since < 1000 { since } else { 0 };
        let over = (me[2] - HIP).rem_euclid(WALL_HEIGHT);
        if (0.1..WALL_HEIGHT - 0.1).contains(&over) {
            leg.stairs += since;
        }
        match place {
            Place::Free => {}
            Place::Hollow(_) => leg.hollow += since,
            Place::Inside(_) => leg.inside += since,
        }
        leg.furthest = leg.furthest.max(apart);
        let three = |p: [f32; 3]| format!("({:.2} {:.2} {:.2})", p[0], p[1], p[2]);
        Some(format!(
            "camera at {}, player at {}, {apart:.2} m apart, walk {}: {place} (world {now})",
            three(camera),
            three(player),
            leg.leg
        ))
    }

    /// # Safety
    /// As `call`, on the script thread.
    pub unsafe fn look(&mut self, image: usize, player: [f32; 3], now: u64) -> Option<String> {
        let read = image + CAMERA;
        if read == 0 || self.leg.is_none() {
            return None;
        }
        let at = super::super::unplace(&unsafe { super::super::call(read, &[]) });
        if !at.iter().all(|v| v.is_finite()) {
            return None;
        }
        self.sample(at, player, now)
    }
}

#[cfg(test)]
mod tests {
    use super::super::house::{self, Choices};
    use super::super::world;
    use super::*;

    fn lenses() -> Vec<(Lens, house::House)> {
        let plans = house::tests::control();
        let turned = site::Site {
            floor: [812.4, -390.2, 21.7],
            yaw: 215.,
            street_z: 20.,
            ..site::Site::SURVEY
        };
        let all = [(site::Site::SURVEY, false), (turned, false), (turned, true)];
        let one = |(site, mirrored)| {
            let choices = Choices::default();
            let h = house::resolve(&plans, choices, site, house::tests::GAME).unwrap();
            let stand = Stand { site, mirrored };
            let (s, house) = (&h.shell, plans[0].house);
            let lens = Lens::new(stand, &s.pieces, &s.climb.shafts, house, plans.len());
            (lens, h)
        };
        all.map(one).into()
    }

    #[test]
    fn a_camera_over_the_ceiling_is_told_from_one_in_the_opening() {
        for (lens, h) in lenses() {
            let shaft = h.shell.climb.shafts[0];
            let at = |[x, y]: [f32; 2], z: f32| lens.stand.point(world([x, y, z]));
            let ceiling = lens.hollows[0].0[0][2];
            assert!((2.9..3.7).contains(&ceiling), "{ceiling}");
            // Behind a player at the head of the flight, beside the opening and
            // past its far end.
            for uv in [[0., 3.4], [1.3, 1.5], [-1.3, 1.5]] {
                let p = shaft.point(uv[0], uv[1]);
                let place = |z| lens.place(at(p, z));
                assert_eq!(place((ceiling + WALL_HEIGHT) * 0.5), Place::Hollow(1));
                assert_eq!(place(ceiling + 0.02), Place::Hollow(1));
                assert_ne!(place(ceiling - 0.1), Place::Hollow(1));
                assert_ne!(place(WALL_HEIGHT + 0.1), Place::Hollow(1));
            }
            // Over the steps and under the ceiling a camera is in the open.
            for (v, z) in [(1.2, WALL_HEIGHT + 1.), (1.2, 3.7), (3.4, 2.8)] {
                let p = shaft.point(0., v);
                assert_eq!(lens.place(at(p, z)), Place::Free, "{v} {z}");
            }
        }
    }

    #[test]
    fn a_camera_in_a_piece_names_it() {
        for (lens, h) in lenses() {
            // Walls of stone and glass are no partitions. The lens knows
            // nothing of the inside of a flight.
            let flight = |p: &Extra| ship::MODELS.iter().any(|m| p.model == mm3(m));
            let solid = |p: &&Extra| p.collision && !flight(p) && facade::bounds(p).is_some();
            let mut found = 0;
            for p in h.shell.pieces.iter().filter(solid) {
                let [a, b] = facade::bounds(p).unwrap().1;
                let middle = std::array::from_fn(|i| (a[i] + b[i]) * 0.5);
                let place = lens.place(lens.stand.point(world(middle)));
                assert_ne!(place, Place::Free, "{p:?}");
                found += 1;
            }
            assert!(found > 2, "{found}");
        }
    }

    #[test]
    fn the_time_between_ceiling_and_floor_is_counted_for_each_walk() {
        let (mut lens, h) = lenses().remove(1);
        let shaft = h.shell.climb.shafts[0];
        let stand = lens.stand;
        let at = |v: f32, z: f32| {
            let [x, y] = shaft.point(0., v);
            stand.point(world([x, y, z]))
        };
        let (free, hollow) = (at(3.4, 2.5), at(3.4, 3.8));
        assert_eq!(lens.sample(free, at(4., 1.05), 1000), None);
        assert_eq!(lens.next("up1"), None);
        let mut said = Vec::new();
        for (camera, up, now) in [
            (free, 1.05, 1150),
            (free, 2., 1300),
            (hollow, 2.5, 1450),
            (hollow, 3., 1600),
            (free, 5.05, 1750),
        ] {
            said.extend(lens.sample(camera, at(2., up), now));
        }
        let hollow = "walk up1: between the ceiling of level 1 and the floor (world 1600)";
        assert!(said[3].ends_with(hollow), "{said:?}");
        assert!(said[4].ends_with("walk up1: free (world 1750)"));
        let line = lens.next("down1").unwrap();
        let start = "camera on the walk up1: 0.30 s between ceiling and floor, 0.00 s inside a piece, 0.45 s of the walk on the stairs, at most ";
        assert!(line.starts_with(start), "{line}");
        // The player is taken home, and the walk ends there.
        let last = lens.sample(free, [1194.8, -1510.5, 2.1], 1900).unwrap();
        assert!(last.starts_with("camera on the walk down1: 0.00 s"));
        assert_eq!(lens.sample(free, [1194.8, -1510.5, 2.1], 2050), None);
    }
}
