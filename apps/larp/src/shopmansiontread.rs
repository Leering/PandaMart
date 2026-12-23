//! Marble overlay for inspected flights. Local metres
//! from the ground deck. Every part is visual only, unsnapped and frozen.
//! Never substitute a facing for a support, change the survey, or accept a
//! hit on any of these meshes. The existing walk remains a continuous slope.
use super::{
    WALL_HEIGHT, jamb,
    stair::{Part, Stair},
};

// HomeScout 20261219-211546-658:298,514. Local +X is the finished face.
// The far corner of the panel lies at [0.021484, 1.51709, 2.9502].
// Turning local Z uphill and local Y across the flight leaves the full
// width inside the side guards, including the loaded 8.3 mm edge lip.
pub const MODEL: &str = "prop_am_bk04_marble_05a_1m517x3";
const FACE: f32 = 0.021484;
const WIDTH: f32 = 1.51709;
const LENGTH: f32 = 2.9502;
const SLOPE_SCALE: f32 = 1.225;
const BRIDGE_SCALE: f32 = 1.15;

pub const BASE: usize = 171;
pub const TREADS: usize = 24;
pub(super) const BACKING: usize = 3;
pub const COUNT: usize = TREADS + BACKING;
// HomeScout 20261219-211546-658:381,571. Use the very same model,
// scale and pose as the marble tops on the trimmed doorway returns.
const TREAD_FACE: f32 = -0.057129;
const HALF_DEPTH: f32 = 0.276367;
// A shallow shadow below the nose, with the rear of each tread buried in
// the marble backing. No gap can expose the structural sockets underneath.
const NOSE: f32 = 0.125;

/// For MODEL only. Use the existing noncolliding finish path: disable
/// collision, set this rotation in degrees converted to radians, and scale.
/// For jamb::MODEL continue to use its existing Face::Top pose unchanged.
pub fn pose(tilt: f32, heading: f32) -> ([f32; 3], f32) {
    let scale = if tilt == 90. {
        BRIDGE_SCALE
    } else {
        SLOPE_SCALE
    };
    ([0., -tilt, heading], scale)
}

// Anchor the midpoint of the lower edge of the visible face. The loaded
// mesh starts within 1.5 mm of its nominal local origin along Z.
fn facing(x: f32, y: f32, z: f32, tilt: f32) -> Part {
    let (_, k) = pose(tilt, 90.);
    let (sin, cos) = tilt.to_radians().sin_cos();
    Part {
        model: MODEL,
        at: [x + WIDTH * k * 0.5, y - FACE * k * cos, z - FACE * k * sin],
        heading: 90.,
        tilt,
    }
}

/// Both supported stair layouts run towards smaller Y. Mirroring moves
/// the centre line in X, and the second flight begins one storey higher.
/// These three faces can also be used without the individual tread noses.
pub(super) fn backing(flight: &Stair) -> Result<[Part; BACKING], &'static str> {
    let x = flight.opening.center()[0];
    let datum = flight.entry[2];
    let lip = flight.opening.min[1];
    let run = flight.run;
    let tilt = flight.parts[0].tilt;
    let foot = lip + run;
    let half = run.hypot(WALL_HEIGHT) * 0.5;
    let overlap = LENGTH * SLOPE_SCALE - half;
    if !(WALL_HEIGHT == 4.
        && (x.abs() - 1.60).abs() < 0.0001
        && (flight.entry[0] - x).abs() < 0.0001
        && (flight.exit[0] - x).abs() < 0.0001
        && (datum == 0. || datum == WALL_HEIGHT)
        && flight.exit[2] == datum + WALL_HEIGHT
        && (lip - 3.35).abs() < 0.0001
        && (run - 5.98689).abs() < 0.0001
        && (tilt - 56.252064).abs() < 0.0001
        && flight.parts[1].tilt == tilt
        && flight.parts[2].tilt == 90.
        && (0.01..0.02).contains(&overlap))
    {
        return Err("unsupported stair finish geometry");
    }
    let (sin, cos) = tilt.to_radians().sin_cos();
    Ok([
        // The panels lap at the central joint with a 4 mm difference
        // in height to keep their broad faces from being coplanar.
        facing(x, foot, datum + 0.013, tilt),
        facing(
            x,
            lip + run * 0.5 + overlap * sin,
            datum + WALL_HEIGHT * 0.5 - overlap * cos + 0.009,
            tilt,
        ),
        // Finish the full turn up to the front wall. Cross the lip by
        // 5 mm and the adjacent floor tiles by ~12 cm on each side.
        facing(x, lip + 0.005, flight.exit[2] + 0.026, 90.),
    ])
}

/// Call after staging the entire untrimmed flight and both room sets.
/// Reject the whole option if the nine supports and guards are not present
/// under the expected budget. Do not evict any structural or room pieces.
pub fn build(flight: &Stair, staged: usize, limit: usize) -> Result<[Part; COUNT], &'static str> {
    if staged != BASE || staged + COUNT > limit {
        return Err("insufficient space or incorrect shell for stair finish");
    }
    let faces = backing(flight)?;
    let x = flight.opening.center()[0];
    let (_, scale) = jamb::Face::Top.pose(0.);
    if x < 0. || flight.entry[2] != 0. || (scale - 1.535).abs() >= 0.0001 {
        return Err("unsupported stair finish geometry");
    }
    let foot = flight.opening.min[1] + flight.run;
    Ok(std::array::from_fn(|i| {
        if i < BACKING {
            return faces[i];
        }
        let t = (i - BACKING) as f32 / TREADS as f32;
        Part {
            model: jamb::MODEL,
            at: [
                x,
                foot - flight.run * t - HALF_DEPTH * scale,
                WALL_HEIGHT * t + NOSE + TREAD_FACE * scale,
            ],
            heading: 0.,
            tilt: jamb::Face::Top.tilt(),
        }
    }))
}

#[cfg(test)]
mod tests {
    use super::super::{
        Design, Rect, RoomDoor,
        edit::{Edge, Layout},
        stair,
    };
    use super::*;

    fn junction() -> Stair {
        let design = Design::default();
        let blank = Layout::blank(28, 18, design.garage);
        let mut suite = blank.clone();
        suite.upstairs = true;
        let source = Layout::from_design(&design).unwrap();
        let mut living = source.rooms[0];
        living.room.floor = Rect::between([-8., 4.], [-4., 8.]);
        living.room.spec.door = RoomDoor::Single;
        living.door_edge = Edge::Right;
        let mut cinema = source.rooms[1];
        cinema.room.floor = Rect::between([-8., 8.], [0., 14.]);
        cinema.room.spec.kind = super::super::RoomKind::Cinema;
        cinema.room.spec.door = RoomDoor::Double;
        cinema.door_edge = Edge::Front;
        cinema.offset_m = 1.5;
        suite.rooms = vec![living, cinema];
        stair::build(&[blank.plan().unwrap(), suite.plan().unwrap()]).unwrap()
    }

    fn close(a: f32, b: f32) {
        assert!((a - b).abs() < 0.00002, "{a} differs from {b}");
    }

    // Independent transform of a point on the nominal +X marble face.
    fn skin(p: Part, y: f32, z: f32) -> [f32; 3] {
        assert_eq!(p.model, MODEL);
        let ([roll, pitch, heading], k) = pose(p.tilt, p.heading);
        assert_eq!((roll, heading), (0., 90.));
        let (sin, cos) = pitch.to_radians().sin_cos();
        [
            p.at[0] - y * k,
            p.at[1] + (FACE * cos + z * sin) * k,
            p.at[2] + (z * cos - FACE * sin) * k,
        ]
    }

    #[test]
    fn faces_reach_both_ends_and_overlap_without_crossing_the_guards() {
        let s = junction();
        let pieces = build(&s, 171, 200).unwrap();
        let [bottom, top, landing, ..] = pieces;
        for (p, lift) in [(bottom, 0.013), (top, 0.009)] {
            for z in [0., LENGTH * 0.5, LENGTH] {
                let [left, y, h] = skin(p, WIDTH, z);
                let right = skin(p, -0.008274138, z)[0];
                assert!(left < 0.85 && right > 2.35);
                assert!(left > 0.85 - 0.215 && right < 2.35 + 0.215);
                close(h - s.height(y), lift);
            }
        }
        close(skin(bottom, 0., 0.)[1], 3.35 + s.run);
        close(skin(top, 0., LENGTH)[1], 3.35);
        let overlap = skin(top, 0., 0.)[1] - skin(bottom, 0., LENGTH)[1];
        assert!(overlap > 0.02 && overlap < 0.03);
        let near = skin(landing, 0., 0.);
        let far = skin(landing, WIDTH, LENGTH);
        assert!(near[0] > 2.35 && far[0] < 0.85);
        assert!(near[1] > 3.35 && far[1] < 0. && far[1] > -0.1);
        close(near[2], 4.026);
        close(far[2], 4.026);
    }

    #[test]
    fn twenty_four_even_horizontal_noses_stay_inside_both_sides() {
        let s = junction();
        let pieces = build(&s, 171, 200).unwrap();
        let mut last: Option<[f32; 2]> = None;
        for &p in &pieces[3..] {
            assert_eq!(p.model, jamb::MODEL);
            let face = jamb::Face::from_tilt(p.tilt).unwrap();
            let (angles, scale) = face.pose(p.heading);
            assert_eq!(angles, [-90., 0., 0.]);
            let y = p.at[1] + 0.276367 * scale;
            let z = p.at[2] + 0.057129 * scale;
            close(z - s.height(y), NOSE);
            let left = p.at[0] - 0.49707 * scale;
            let right = p.at[0] + 0.49756396 * scale;
            assert!(left < 0.85 && left > 0.83 && right > 2.35 && right < 2.37);
            // The back of the tread lies inside the slope or under the
            // landing. At the nose a narrow shadow separates it from the skin.
            assert!(z < s.height(y - 0.552734 * scale));
            let gap = p.at[2] - 0.0070177773 * scale - s.height(y) - 0.013;
            assert!((0.01..0.02).contains(&gap));
            if let Some([prev_y, prev_z]) = last {
                close(prev_y - y, 0.249454);
                close(z - prev_z, 1. / 6.);
            }
            last = Some([y, z]);
        }
        assert_eq!(pieces[3..].len(), 24);
        assert!(last.unwrap()[1] < 4.);
    }

    #[test]
    fn no_finish_can_be_a_survey_owner_or_replace_a_piece() {
        let s = junction();
        let before = s.parts;
        let pieces = build(&s, 171, 200).unwrap();
        assert_eq!(s.parts, before);
        assert_eq!(s.probes.len(), 113);
        assert_eq!(171 + pieces.len(), 198);
        for (i, part) in pieces.iter().enumerate() {
            assert!(s.probes.iter().all(|q| q.owner.model != part.model));
            assert!(
                pieces[..i]
                    .iter()
                    .all(|p| p.model != part.model || p.at != part.at)
            );
        }
        for count in [0, 170, 172, 183, usize::MAX] {
            assert!(build(&s, count, 200).is_err());
        }
        assert!(build(&s, 171, 197).is_err());
        let mut wrong = s;
        wrong.run += 0.01;
        assert!(build(&wrong, 171, 200).is_err());
    }
}
