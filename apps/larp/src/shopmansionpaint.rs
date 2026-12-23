//! Floors of the rooms in the material of their style, on the finished floor of
//! the house. All of it is visual only, because it carries a player up to 1 cm
//! over its face for each unit of its scale (HomeScout 20261222-080648-367).
use super::super::mansionplan::{Plan, Rect};
use super::budget::{Terms, Want};
use super::envelope::PROUD;
use super::interior::Material;
use super::rooms::{Footing, Rooms};
use super::sheet::{BROAD, Plate, Stone, broad};
use super::{Extra, Shell, WALL_HEIGHT, facade, furnish};

/// Leaves reach this far short of the wall line, behind the stone of the
/// wall.
const EDGE: f32 = 0.08;
const JOINT: f32 = 0.052;
/// Where two leaves overlap, one lies this far over the other.
const SKIN: f32 = 0.0015;
/// Beyond this scale the edge of a leaf would show as a step.
const LARGEST: f32 = 3.2;
/// Leaves along and across a room, and all of them. More are not worth the
/// floor of a style. A floor which the player asked for may take the rest.
const STYLED: [usize; 3] = [3, 4, 6];
const ASKED: [usize; 3] = [6, 8, 24];
/// Polished face of the lowest leaf over the deck. The player stands on the
/// white sheet of the house, so it lies no higher over the marble of the house
/// than that has to lie over the sheet, which nowhere shows through.
const LAID: f32 = furnish::SURFACE + PROUD;
/// The marble is smooth, and a thin rug at this height shows on it.
const ON_MARBLE: f32 = 0.034;

/// How far the peaks of a stone of this scale lie over its lowest places. No
/// stone is drawn lower than the height it is laid at.
fn peaks(stone: Stone, scale: f32) -> f32 {
    let [least, _, most] = stone.rise();
    (most - least) * scale
}

/// Face of the leaves of a room which has a floor of its own, clear of all of
/// the stone below them. `grain` is the scale of that.
fn laid(house: Material, grain: f32) -> f32 {
    LAID + peaks(house.stone(), grain)
}

/// `grain` is the scale of the grey stone in the rest of the house, None where
/// the floors are models of ours: in these all stone is smooth.
fn footing(floor: Material, house: Material, grain: Option<f32>) -> Footing {
    let own = floor != house;
    let smooth = floor == Material::Marble || grain.is_none();
    let grain = grain.unwrap_or(0.);
    let (face, stand, grain) = if own {
        let face = laid(house, grain);
        (face, face + SKIN, LARGEST)
    } else {
        (furnish::SURFACE, furnish::SURFACE, grain)
    };
    let [rug, low] = match smooth {
        true if own => [face + 0.0065, face + 0.0025],
        true => [ON_MARBLE, face + 0.001],
        false => [face.max(stand) + peaks(Stone::Grey, grain); 2],
    };
    Footing { stand, rug, low }
}

/// Heights in the halls of a styled house.
pub(super) fn hall(rooms: &Rooms) -> Footing {
    let house = rooms.interior.ground();
    footing(house, house, rooms.grain)
}

/// What carries a player on the leaves of such a floor, laid at `z`. The sheet
/// of the house lies too deep under the uneven stone. White sheets right below
/// the lowest leaf end under the last centimeter of the outer ones, so that a
/// foot in the doorway stands on them too.
fn bearing(leaves: &[Extra], z: f32) -> Option<Vec<Extra>> {
    let boxes = leaves.iter().filter_map(|p| Some(facade::bounds(p)?.1));
    let all = boxes.map(|[a, b]| Rect::between([a[0], a[1]], [b[0], b[1]]));
    let r = all.reduce(Rect::union)?;
    let less = |by: f32| Rect {
        min: r.min.map(|v| v + by),
        max: r.max.map(|v| v - by),
    };
    let sheet = Plate::edge(Stone::Plaster, less(0.012), less(0.004))?;
    let solid = |p| Extra {
        collision: true,
        ..p
    };
    let all = sheet.lay(Stone::Plaster, z - PROUD, false);
    Some(all.map(solid).collect())
}

/// The fewest leaves which cover a room, or None. No part of them is drawn
/// lower than `z`.
fn sheets(r: Rect, stone: Stone, z: f32, most: [usize; 3]) -> Option<Vec<Extra>> {
    let [wide, long] = BROAD;
    let size: [f32; 2] = std::array::from_fn(|i| r.max[i] - r.min[i]);
    let mut best: Option<(usize, f32, usize, [usize; 2])> = None;
    for along in 0..2 {
        let span = [size[along], size[1 - along]].map(|v| v - 2. * EDGE);
        for a in 1..=most[0] {
            for b in 1..=most[1] {
                let need =
                    |v: f32, n: usize, one: f32| (v + (n - 1) as f32 * JOINT) / (n as f32 * one);
                let k = need(span[0], a, long).max(need(span[1], b, wide));
                // A leaf may end under the wall, but not behind it.
                let fits = k <= LARGEST
                    && long * k <= size[along] + 0.02
                    && wide * k <= size[1 - along] + 0.02;
                if fits && a * b <= most[2] && best.is_none_or(|o| (a * b, k) < (o.0, o.1)) {
                    best = Some((a * b, k, along, [a, b]));
                }
            }
        }
    }
    let (_, k, along, n) = best?;
    let k = (k * 1000.).ceil() / 1000.;
    let middle = r.center();
    let mut out = Vec::new();
    for i in 0..n[0] {
        for j in 0..n[1] {
            let step = |i: usize, n: usize, v: f32, one: f32| {
                let room = v - 2. * EDGE - one * k;
                if n == 1 {
                    0.
                } else {
                    room * (i as f32 / (n - 1) as f32 - 0.5)
                }
            };
            let mut at = middle;
            at[along] += step(i, n[0], size[along], long);
            at[1 - along] += step(j, n[1], size[1 - along], wide);
            // One long edge has a dark lip. Keep it at the wall.
            let far = 2 * j + 1 > n[1];
            // Two leaves of one height meet only at the corners, below a
            // third one.
            let skin = (i % 2 + j % 2) as f32 * SKIN;
            let at = [at[0], at[1], z + skin - stone.rise()[0] * k];
            out.push(broad(stone, at, along == 0, far == (along == 0), k));
        }
    }
    Some(out)
}

/// The floor which room `i` would like, or None where the one of the house
/// stays. On uneven stone it takes sheets of its own, so only a room whose
/// floor or style the player chose gets it there.
fn wanted(plans: &[Plan], rooms: &Rooms, level: usize, i: usize) -> Option<(Material, Vec<Extra>)> {
    let room = &plans[level].rooms[i];
    let of = &rooms.interior;
    let material = of.floor_of(level, i, room.spec.finish);
    let house = of.ground();
    let own = of.room(level, i);
    let chosen = own.floor.is_some() || own.style.is_some();
    let uneven = house == Material::Stone;
    if material == house || uneven && !chosen {
        return None;
    }
    let z = level as f32 * WALL_HEIGHT + laid(house, rooms.grain.unwrap_or(0.));
    let most = match own.floor {
        Some(_) => ASKED,
        None => STYLED,
    };
    let mut out = sheets(room.floor, material.stone(), z, most)?;
    if uneven {
        out.extend(bearing(&out, z)?);
    }
    Some((material, out))
}

/// Heights at which a room is furnished.
pub(super) fn underfoot(
    plans: &[Plan],
    rooms: &Rooms,
    terms: &Terms,
    level: usize,
    i: usize,
) -> Footing {
    let house = rooms.interior.ground();
    let laid = terms.takes(Want::Floor(level, i));
    let laid = laid.then(|| wanted(plans, rooms, level, i)).flatten();
    footing(laid.map_or(house, |f| f.0), house, rooms.grain)
}

/// Rooms whose floor differs from the one of the house, and what it takes.
pub(super) fn floors(plans: &[Plan], rooms: &Rooms) -> Vec<(usize, usize, usize)> {
    let mut out = Vec::new();
    for (level, plan) in plans.iter().enumerate() {
        for i in 0..plan.rooms.len() {
            out.extend(wanted(plans, rooms, level, i).map(|f| (level, i, f.1.len())));
        }
    }
    out
}

/// Lay the floors of the rooms.
pub(super) fn dress(s: &mut Shell, plans: &[Plan]) {
    let Some(rooms) = s.terms.rooms.clone() else {
        return;
    };
    for (level, plan) in plans.iter().enumerate() {
        for i in 0..plan.rooms.len() {
            if s.terms.takes(Want::Floor(level, i))
                && let Some((material, laid)) = wanted(plans, &rooms, level, i)
            {
                s.finishes += laid.len();
                let z = self::laid(rooms.interior.ground(), rooms.grain.unwrap_or(0.));
                s.fabric.floor(level, &laid, material.stone(), z);
                s.pieces.extend(laid);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{ORIGIN, Role, mm3, sheet};
    use super::*;

    fn covers(parts: &[Extra], r: Rect, by: f32) -> bool {
        let boxes: Vec<_> = parts.iter().map(|p| outline(p).unwrap()).collect();
        let n = 60;
        (0..=n).all(|i| {
            (0..=n).all(|j| {
                let at = |a: usize, i: usize| {
                    r.min[a] + by + (r.max[a] - r.min[a] - 2. * by) * i as f32 / n as f32
                };
                let q = [at(0, i), at(1, j)];
                boxes
                    .iter()
                    .any(|b| (0..2).all(|a| b.min[a] <= q[a] + 0.001 && q[a] <= b.max[a] + 0.001))
            })
        })
    }

    /// The polished face seen from above.
    fn outline(p: &Extra) -> Option<Rect> {
        let stone = [Stone::Grey, Stone::Pale]
            .into_iter()
            .find(|l| mm3(l.broad()) == p.model)?;
        let [x, y, z] = stone.broad_middle();
        let [wide, long] = BROAD.map(|v| v / 2.);
        let ends = [[x, y - wide, z - long], [x, y + wide, z + long]];
        let [a, b] = ends.map(|q| {
            let d = super::super::site::turned(q.map(|v| v * p.scale), p);
            [0, 1].map(|i| p.at[i] - ORIGIN[i] + d[i])
        });
        Some(Rect::between(
            [a[0].min(b[0]), a[1].min(b[1])],
            [a[0].max(b[0]), a[1].max(b[1])],
        ))
    }

    #[test]
    fn sheets_cover_a_room_and_stay_inside_its_walls() {
        let mut most = [0; 2];
        for w in 6..=24 {
            for d in 6..=20 {
                let [w, d] = [w, d].map(|v| v as f32 * 0.5);
                let r = Rect::between([-3., 2.], [w - 3., 2. + d]);
                let ways = [Stone::Pale, Stone::Grey].map(|s| [(s, 0, STYLED), (s, 1, ASKED)]);
                for (stone, asked, limits) in ways.into_iter().flatten() {
                    let Some(parts) = sheets(r, stone, LAID, limits) else {
                        assert!(asked == 0, "{w} x {d}");
                        assert!(w * d > 45. || w.max(d) / w.min(d) > 1.9, "{w} x {d}");
                        continue;
                    };
                    most[asked] = most[asked].max(parts.len());
                    let whole = covers(&parts, r, EDGE + 0.002);
                    assert!(whole, "{w} x {d}: {}", parts.len());
                    for p in &parts {
                        let b = outline(p).unwrap();
                        for i in 0..2 {
                            assert!(b.min[i] >= r.min[i] - 0.012 && b.max[i] <= r.max[i] + 0.012);
                        }
                        assert!(!p.collision);
                        assert_eq!(p.role, Role::Finish);
                    }
                }
            }
        }
        assert!(most[0] <= STYLED[2] && most[1] <= ASKED[2], "{most:?}");
        let r = Rect::between([0., 0.], [6., 5.]);
        for limits in [STYLED, ASKED] {
            assert_eq!(sheets(r, Stone::Grey, LAID, limits).unwrap().len(), 2);
        }
    }

    /// The leaves of a large floor lie in three heights. Two of the same may
    /// only overlap where a higher one hides it.
    #[test]
    fn leaves_of_one_height_flicker_nowhere() {
        let meet = |a: Rect, b: Rect| Rect {
            min: [0, 1].map(|i| a.min[i].max(b.min[i])),
            max: [0, 1].map(|i| a.max[i].min(b.max[i])),
        };
        let mut corners = 0;
        for size in [[7., 6.], [12., 9.], [14., 14.], [20., 9.]] {
            let r = Rect::between([0., 0.], size);
            let parts = sheets(r, Stone::Pale, LAID, ASKED).unwrap();
            let laid = |p: &Extra| (sheet::drawn(p).unwrap()[0], outline(p).unwrap());
            let all: Vec<_> = parts.iter().map(laid).collect();
            for (z, _) in &all {
                assert!(
                    (LAID - 0.0001..LAID + 2. * SKIN + 0.0001).contains(z),
                    "{z}"
                );
            }
            for (i, a) in all.iter().enumerate() {
                for b in &all[i + 1..] {
                    let both = meet(a.1, b.1);
                    let open = (0..2).all(|i| both.max[i] - both.min[i] > 0.001);
                    if !open || (a.0 - b.0).abs() > SKIN * 0.9 {
                        continue;
                    }
                    corners += 1;
                    let hidden = all.iter().any(|(z, r)| {
                        *z > a.0 + SKIN * 0.9
                            && (0..2).all(|i| {
                                r.min[i] < both.min[i] + 0.001 && both.max[i] - 0.001 < r.max[i]
                            })
                    });
                    assert!(hidden, "{size:?}: {both:?} at {}", a.0);
                }
            }
        }
        assert!(corners > 0);
    }

    /// Heights over the deck from the pictures named at `Stone::rise`. The
    /// stone lay as high as marble there. Now it lies lower by as much as all
    /// of it is drawn over its box.
    #[test]
    fn a_rug_lies_above_the_stone_and_furniture_never_hangs_over_it() {
        for scale in [9.8, 11.8] {
            for floor in [Material::Stone, Material::Marble] {
                let on = footing(floor, Material::Stone, Some(scale));
                // Any floor of a room covers the uneven one below it.
                let lower = Stone::Grey.rise()[0] * scale;
                assert!(on.rug >= 0.054 - lower, "{floor:?} {on:?}");
                assert!(on.stand < on.rug && on.rug < 0.10);
                // No part of a rug goes into the floor it lies on.
                assert!(on.stand < on.low && on.low <= on.rug, "{on:?}");
            }
            let on = footing(Material::Stone, Material::Stone, Some(scale));
            let lower = Stone::Grey.rise()[0] * scale;
            assert!(
                on.stand <= furnish::SURFACE + 0.0031 * scale - lower,
                "{on:?}"
            );
        }
        let marble = footing(Material::Marble, Material::Marble, Some(0.));
        assert_eq!(
            marble,
            Footing {
                stand: furnish::SURFACE,
                rug: ON_MARBLE,
                low: 0.019,
            }
        );
        let own = footing(Material::Stone, Material::Marble, Some(0.));
        assert!(own.stand > LAID && own.rug > own.stand && own.low == own.rug);
        // In a model of ours the grey stone is as smooth as the marble.
        assert_eq!(footing(Material::Stone, Material::Stone, None), marble);
        let own = footing(Material::Stone, Material::Marble, None);
        assert_eq!(own, footing(Material::Marble, Material::Stone, None));
        assert!(own.stand < LAID + 0.002);
    }
}
