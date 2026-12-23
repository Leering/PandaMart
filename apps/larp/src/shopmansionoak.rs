//! Collision-free wood finish for the bedroom inspection. Reserve furniture
//! and walls first. A room gets a complete surface or keeps the base finish.
use super::super::mansionplan::{Finish, Rect, RoomKind};
use super::budget::Want;
use super::{Extra, ORIGIN, Plan, Shell, WALL_HEIGHT, mm3, world};

pub(super) const MODEL: &str = "prop_am_chopping_board_02a";
pub(super) const SCALE: f32 = 3.84;
// Measured bounds in metres. Allow for the rounded rim and the small
// difference between the declared and loaded mesh.
const LONG: f32 = 0.44043 * SCALE;
const SHORT: f32 = 0.320312 * SCALE;
const THICK: f32 = 0.048132 * SCALE;
const BORDER: f32 = 0.004;
const LAP: f32 = 0.012;
// In 034928-530 the marble still showed through several boards even
// though all fifteen pivots were correct. Lift the diffuse face above
// the highest stone course while retaining the bed and table datum.
const FACE_LIFT: f32 = 0.020;
const TOP: f32 = 0.034;

fn arrangement(span: [f32; 2], pitch: [f32; 2]) -> [usize; 2] {
    std::array::from_fn(|axis| ((span[axis] - LAP) / (pitch[axis] - LAP)).ceil() as usize)
}

fn surface(rect: Rect, level: usize, spare: usize) -> Option<Vec<Extra>> {
    let span: [f32; 2] = std::array::from_fn(|a| rect.max[a] - rect.min[a] - 2. * BORDER);
    if span.iter().any(|s| !s.is_finite() || *s <= LONG) {
        return None;
    }
    let (size, [nx, ny], heading) = [([LONG, SHORT], 0.), ([SHORT, LONG], 90.)]
        .map(|(s, h)| (s, arrangement(span, s), h))
        .into_iter()
        .min_by_key(|(_, [x, y], _)| x.saturating_mul(*y))?;
    let n = nx.checked_mul(ny)?;
    if n > spare {
        return None;
    }
    let center = |axis: usize, i: usize, total: usize| {
        rect.min[axis]
            + BORDER
            + 0.5 * size[axis]
            + (span[axis] - size[axis]) * i as f32 / (total - 1) as f32
    };
    let mut tiles = Vec::with_capacity(n);
    for i in 0..nx {
        for j in 0..ny {
            // Stagger even diagonally touching faces to avoid depth flicker.
            let z = level as f32 * WALL_HEIGHT + TOP + FACE_LIFT
                - THICK
                - 0.002 * (2 * (i % 2) + j % 2) as f32;
            tiles.push(Extra {
                model: mm3(MODEL),
                at: world([center(0, i, nx), center(1, j, ny), z]),
                heading,
                tilt: 0.,
                nosnap: true,
                ..Extra::PLAIN
            });
        }
    }
    Some(tiles)
}

pub(super) fn bedrooms(shell: &mut Shell, plans: &[Plan], mut spare: usize) {
    for (level, plan) in plans.iter().enumerate() {
        for (i, room) in plan.rooms.iter().enumerate() {
            if !shell.terms.takes(Want::Oak(level, i))
                || room.spec.kind != RoomKind::Bedroom
                || room.spec.finish != Finish::Oak
            {
                continue;
            }
            let rect = room.floor;
            let Some(tiles) = surface(rect, level, spare) else {
                continue;
            };
            spare -= tiles.len();
            shell.finishes += tiles.len();
            shell.pieces.extend(tiles);
            for item in shell.furnishings.iter_mut().flatten() {
                if item.level == level
                    && (0..2).all(|a| {
                        let v = item.prop.at[a] - ORIGIN[a];
                        v > rect.min[a] && v < rect.max[a]
                    })
                {
                    item.prop.at[2] += TOP - super::furnish::SURFACE;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rotated_wood_fits_the_whole_bedroom_or_is_omitted() {
        let room = Rect::between([4., 7.], [10., 12.]);
        assert!(surface(room, 1, 14).is_none());
        let panels = surface(room, 1, 15).unwrap();
        assert_eq!(panels.len(), 15);
        for p in &panels {
            assert!(p.nosnap && p.heading == 90. && p.tilt == 0.);
            let height = p.at[2] - ORIGIN[2] - WALL_HEIGHT + THICK;
            assert!((0.0479..=0.0541).contains(&height));
        }
        for (a, size) in [SHORT, LONG].into_iter().enumerate() {
            let mut coords: Vec<_> = panels.iter().map(|p| p.at[a] - ORIGIN[a]).collect();
            coords.sort_by(f32::total_cmp);
            coords.dedup();
            assert!((coords[0] - size / 2. - room.min[a] - BORDER).abs() < 0.001);
            assert!((coords.last().unwrap() + size / 2. - room.max[a] + BORDER).abs() < 0.001);
            assert!(coords.windows(2).all(|w| w[1] - w[0] < size - LAP + 0.001));
        }
    }
}
