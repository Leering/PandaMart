//! Plain uprights and street glazing on complete stacks, glass guards on
//! the pair. Keep every original opening, landing, and structural contact.
//! Only the original walls and guards can pass the rays.
use crate::modaddr::vise;
use super::super::Role;
use super::{
    Extra, Plan, Shell, WALL_HEIGHT, assemble_pair, mm3, stair, stair_piece, walls, world,
};
use stair::{Part, pair};

pub(in super::super) const GLASS: &str = "prop_am_tw10_09_motel_window_glass_01a";
pub(super) const GUARDS: usize = 8;
pub(super) const INVINCIBLE: crate::modaddr::Addr = vise::ENTITY::SET_ENTITY_INVINCIBLE;
const SHORT: &str = "prefab_am_wall_partition_03a";
const LONG: &str = "prefab_am_wall_partition_04a";
const SHORT_PLAIN: &str = "prefab_am_wall_partition_03d";
const LONG_PLAIN: &str = "prefab_am_wall_partition_04d";
pub(super) const PLAIN: &str = LONG_PLAIN;

// IslandBuy 20261216-103420-683. Local lower left pivot, XY depth
// -0.005371 to +0.004883, Z 0..1.32129. The two signs of yaw align
// local X with the run and distinguish both sizes on the middle deck.
pub(super) const WIDTH: f32 = 2.13672;
const LOWER: f32 = 90.;
const UPPER: f32 = 270.;
const STREET: f32 = 180.;

/// A pane `width` metres wide. It is only looked at: the wall behind it
/// keeps the collision.
fn pane(width: f32, at: [f32; 3], heading: f32) -> Extra {
    Extra {
        model: mm3(GLASS),
        at: world(at),
        heading,
        nosnap: true,
        scale: width / WIDTH,
        collision: false,
        role: Role::Glass,
        ..Extra::PLAIN
    }
}

/// Glass beside a stair, whose two sizes stand in opposite directions.
pub(super) fn guard_pane(heading: f32) -> Extra {
    pane(if heading == LOWER { 6. } else { 4.5 }, [0.; 3], heading)
}

/// The plain model which replaces a stock partition on complete stacks.
pub(super) fn plain(model: &'static str) -> &'static str {
    match model {
        SHORT => SHORT_PLAIN,
        LONG => LONG_PLAIN,
        _ => model,
    }
}

/// The one live object for an exact staged piece.
pub(super) fn live(props: &[super::Prop], now: u64, q: Extra) -> Option<[u64; 2]> {
    props
        .iter()
        .find(|p| {
            super::active_part(p, now)
                && p.entity[0] != 0
                && p.model == q.model
                && p.at == q.at
                && p.nosnap
                && p.heading == q.heading
                && p.tilt == q.tilt
        })
        .map(|p| p.entity)
}

/// How far a ray may stop from the face of a wall. A scaled partition is
/// thicker, and any inset of its collision grows with it.
pub(super) fn slack(face: f32) -> f32 {
    0.05 * (face.abs() / 0.11).max(1.)
}

/// Repeat a wall's own survey ray. It must stop at the same object and
/// face as before the wall was hidden.
pub(super) fn held(
    probes: &[super::Sample],
    level: usize,
    center: [f32; 2],
    owners: &[[u64; 2]],
    mut contact: impl FnMut([[f32; 3]; 2]) -> Option<([u64; 2], [f32; 3])>,
) -> bool {
    let Some(sample) = probes
        .iter()
        .find(|p| p.level == level && p.check == super::Check::Wall && p.at == center)
    else {
        return false;
    };
    let expected = match sample.across {
        Some((axis, face)) => {
            let mut at = sample.ray()[1];
            at[axis] += face;
            at
        }
        None => world([center[0], center[1], level as f32 * WALL_HEIGHT + 3.59424]),
    };
    let most = sample.across.map_or(0.05, |(_, face)| slack(face));
    contact(sample.ray())
        .is_some_and(|(id, at)| owners.contains(&id) && super::super::dist(at, expected) < most)
}

/// Marks a house whose outside walls are finished, for the dining group.
pub(super) struct Street;

impl Street {
    pub fn has_garden(&self) -> bool {
        true
    }
}

// The side of a room may face the garden, but a feature wall needs a
// solid backing. Don't punch glass behind a screen, private room or vault.
pub(in super::super) fn garden_window(
    plan: &Plan,
) -> Option<(super::super::mansionplan::Span, f32)> {
    use super::super::mansionplan::{Axis, Rect, Roof, RoomKind, Span};
    let run = Span::new(Axis::X, 18., -14., 14.);
    if plan.house != Rect::between([-14., 0.], [14., 18.])
        || plan.roof != Roof::Flat.faces(plan.house)
        || !plan.walls.contains(&run)
    {
        return None;
    }
    let mut count = 0;
    for room in plan.rooms.iter().filter(|r| r.floor.max[1] == run.at) {
        if !matches!(
            room.spec.kind,
            RoomKind::Aquarium
                | RoomKind::Dining
                | RoomKind::Library
                | RoomKind::Living
                | RoomKind::Study
        ) || room.inward(plan)?.0 != 0
        {
            return None;
        }
        count += 1;
    }
    (count > 0).then_some((run, 7. / WIDTH))
}

fn side(old: Part) -> Result<Part, &'static str> {
    let (heading, start) = match old.model {
        LONG => (LOWER, -3.),
        SHORT => (UPPER, 2.25),
        _ => return Err("unexpected side support"),
    };
    if old.heading != 90. || old.tilt != 0. {
        return Err("unexpected guard rotation");
    }
    let [x, y, z] = old.at;
    Ok(Part {
        model: GLASS,
        at: [x, y + start, z],
        heading,
        tilt: 0.,
    })
}

// Resolve the three independent contacts on each original support.
// Called only after assembly_owners has verified every live identity.
pub(super) fn supports(
    probes: &[stair::Probe],
    props: &[super::Prop],
    now: u64,
) -> Option<[[u64; 2]; GUARDS]> {
    let mut hits: Vec<([u64; 2], usize)> = Vec::new();
    for p in probes
        .iter()
        .filter(|p| p.check == stair::Check::Guard && matches!(p.owner.model, SHORT | LONG))
    {
        let q = stair_piece(p.owner);
        let entity = props
            .iter()
            .find(|p| {
                super::active_part(p, now)
                    && p.nosnap
                    && p.at == q.at
                    && p.heading == q.heading
                    && p.model == q.model
                    && p.tilt == q.tilt
            })?
            .entity;
        if entity[0] == 0 {
            return None;
        }
        if let Some((_, n)) = hits.iter_mut().find(|hit| hit.0 == entity) {
            *n += 1;
        } else {
            hits.push((entity, 1usize));
        }
    }
    if hits.len() != GUARDS || hits.iter().any(|(_, n)| *n != 3) {
        return None;
    }
    Some(std::array::from_fn(|i| hits[i].0))
}

// Preserve the maker's unique (model, position) identity and piece order.
fn replace(parts: &mut [Extra], before: Extra, after: Extra) -> Result<(), &'static str> {
    if !after.at.into_iter().all(f32::is_finite)
        || parts
            .iter()
            .any(|p| p.model == after.model && p.at == after.at)
        || parts.iter().filter(|&&p| p == before).count() != 1
    {
        return Err("ambiguous structural exchange");
    }
    let part = parts
        .iter_mut()
        .find(|p| **p == before)
        .ok_or("missing structural part")?;
    *part = after;
    Ok(())
}

/// Use the wall list as the authority. Other pieces can use the same
/// model names, including the guard supports on the paired stair.
pub(super) fn plain_walls(parts: &mut [Extra], plans: &[Plan]) -> Result<(), &'static str> {
    // The D models fit inside the measured A envelopes at the same origin.
    // Only the forward faces in frames 3545/3700 have been inspected.
    // Do not substitute the sloping 01a supports, short ends, jambs, or
    // any horizontal 04d slab (same asset as LONG_PLAIN but tilted 90°).
    for (level, plan) in plans.iter().enumerate() {
        for wall in walls::panels(plan).map_err(|_| "invalid wall layout")? {
            let new = match wall.model {
                SHORT => SHORT_PLAIN,
                LONG => LONG_PLAIN,
                _ => continue,
            };
            let mut at = wall.at;
            at[2] += level as f32 * WALL_HEIGHT;
            let before = Extra {
                model: mm3(wall.model),
                at: world(at),
                heading: wall.heading,
                nosnap: true,
                tilt: 0.,
                ..Extra::PLAIN
            };
            replace(
                parts,
                before,
                Extra {
                    model: mm3(new),
                    ..before
                },
            )?;
        }
    }
    Ok(())
}

/// Assemble privately, then return the complete inspection or an error.
/// The two-storey and single-flight paths never call this function.
pub(super) fn build(plans: &[Plan]) -> Result<Shell, &'static str> {
    let mut shell = assemble_pair(plans)?;
    let route = shell.pair.as_ref().ok_or("missing paired flights")?;
    for flight in &route.flights {
        for slot in [3, 4, 6, 7] {
            let original = flight.parts[slot];
            let pane = stair_piece(side(original)?);
            if flight
                .probes
                .iter()
                .filter(|p| p.check == stair::Check::Guard && p.owner == original)
                .count()
                != 3
                || !shell.pieces.contains(&stair_piece(original))
                || shell
                    .pieces
                    .iter()
                    .any(|p| p.model == pane.model && p.at == pane.at)
            {
                return Err("missing guard or duplicate pane");
            }
            shell.pieces.push(pane);
        }
    }
    plain_walls(&mut shell.pieces, plans)?;
    if shell.pieces.len() != pair::TOTAL + GUARDS
        || shell
            .pieces
            .iter()
            .filter(|p| p.model == mm3(GLASS))
            .count()
            != GUARDS
        || route
            .probes()
            .any(|probe| !shell.pieces.contains(&stair_piece(probe.owner)))
    {
        return Err("incomplete glass inspection");
    }
    Ok(shell)
}

#[cfg(test)]
mod tests {
    use super::super::{
        Check, Checks, KEY, Prop, PropState, assembly_owners, floor, pair_passed, stair_hit,
        stair_index,
    };
    use super::*;

    fn close(actual: f32, expected: f32) {
        assert!(
            (actual - expected).abs() < 0.00002,
            "{actual} vs {expected}"
        );
    }

    // Recover the world-axis box from all eight corners of the archived
    // loaded model. Keep independent raw measurements here to catch a bad
    // pivot, heading, scale or accidentally using unloaded dimensions.
    fn bounds(p: Part) -> [[f32; 3]; 2] {
        assert_eq!(p.model, GLASS);
        assert_eq!(p.tilt, 0.);
        let (s, c) = p.heading.to_radians().sin_cos();
        let k = match p.heading {
            90. => 6.,
            270. => 4.5,
            180. => 12.73,
            _ => 7.,
        } / 2.13672;
        let mut lo = [f32::INFINITY; 3];
        let mut hi = [f32::NEG_INFINITY; 3];
        for x in [0., 2.13672] {
            for y in [-0.005371, 0.004883] {
                for z in [0., 1.32129] {
                    let q = [c * x - s * y, s * x + c * y, z];
                    for i in 0..3 {
                        let value = p.at[i] + k * q[i];
                        lo[i] = lo[i].min(value);
                        hi[i] = hi[i].max(value);
                    }
                }
            }
        }
        [lo, hi]
    }

    #[test]
    fn the_loaded_side_boxes_are_inside_the_old_guards_and_clear_both_turns() {
        let plans = pair::suite().unwrap();
        let route = build(&plans).unwrap().pair.unwrap();
        for s in &route.flights {
            let x = s.entry[0];
            for (slot, left, high) in [
                (3, true, false),
                (4, false, false),
                (6, true, true),
                (7, false, true),
            ] {
                let pane = side(s.parts[slot]).unwrap();
                let [lo, hi] = bounds(pane);
                let bottom = if high { s.exit[2] } else { s.entry[2] };
                close(lo[1], 3.35);
                close(hi[1], if high { 7.85 } else { 9.35 });
                close(lo[2] - bottom, 0.);
                close(hi[2] - bottom, if high { 2.782679 } else { 3.710238 });
                close(hi[0] - lo[0], if high { 0.021595 } else { 0.028794 });
                assert!(hi[2] < bottom + WALL_HEIGHT);
                if left {
                    assert!(hi[0] <= x - 0.75 + 0.00001);
                    assert!(lo[0] >= x - 0.75 - 0.227005);
                } else {
                    assert!(lo[0] >= x + 0.75 - 0.00001);
                    assert!(hi[0] <= x + 0.75 + 0.227005);
                }
            }
            for slot in [5, 8] {
                assert_eq!(s.parts[slot].model, "prop_am_wall_partition_01a");
            }
        }
        let [first, second] = route.flights;
        let west = bounds(side(first.parts[7]).unwrap())[1][0];
        let east = bounds(side(second.parts[3]).unwrap())[0][0];
        assert!(west < -0.61 && east > 0.61 && east - west > 1.22);
        for (heading, length) in [(90., 6.), (270., 4.5)] {
            close(guard_pane(heading).scale * WIDTH, length);
        }
    }

    #[test]
    fn glass_is_an_additional_finish_and_never_a_probe_owner() {
        let plans = pair::suite().unwrap();
        let old = assemble_pair(&plans).unwrap();
        let new = build(&plans).unwrap();
        assert_eq!(new.pieces.len(), old.pieces.len() + GUARDS);
        assert!(
            new.pieces[pair::TOTAL..]
                .iter()
                .all(|p| p.model == mm3(GLASS) && p.nosnap)
        );
        let route = new.pair.as_ref().unwrap();
        assert_eq!(route.probes().count(), 284);
        assert_eq!(new.probes.len(), 218);
        for (a, b) in old.probes.iter().zip(&new.probes) {
            assert_eq!((a.check, a.level, a.ray()), (b.check, b.level, b.ray()));
        }
        for (a, b) in old.pair.as_ref().unwrap().probes().zip(route.probes()) {
            assert_eq!(
                (a.owner, a.from, a.to, a.expected, a.check),
                (b.owner, b.from, b.to, b.expected, b.check)
            );
            assert_ne!(b.owner.model, GLASS);
        }
        for part in route.parts().filter(|p| matches!(p.model, SHORT | LONG)) {
            assert!(new.pieces.contains(&stair_piece(part)));
            assert!(new.pieces[pair::TOTAL..].contains(&stair_piece(side(part).unwrap())));
        }
    }

    #[test]
    fn a_missing_wrong_or_displaced_pane_fails_the_survey_and_walk_gate() {
        let shell = build(&pair::suite().unwrap()).unwrap();
        let props: Vec<_> = shell
            .pieces
            .iter()
            .enumerate()
            .map(|(i, q)| {
                let mut p = Prop::new(q.model, q.at, q.heading, q.nosnap, None, 900, 0);
                p.entity = [i as u64 + 1, 8];
                p.extra = Some(KEY);
                p.tilt = q.tilt;
                p.state = PropState::Made;
                p
            })
            .collect();
        let ids = assembly_owners(&shell.pieces, &props, 100, pair::TOTAL + GUARDS).unwrap();
        let route = shell.pair.as_ref().unwrap();
        let probes: Vec<_> = route.probes().copied().collect();
        let supports = super::supports(&probes, &props, 100).unwrap();
        assert_eq!(supports.len(), GUARDS);
        assert!(
            assembly_owners(
                &shell.pieces,
                &props[..props.len() - 1],
                100,
                pair::TOTAL + GUARDS
            )
            .is_none()
        );
        for probe in route
            .probes()
            .filter(|p| matches!(p.owner.model, SHORT | LONG))
        {
            let i = shell
                .pieces
                .iter()
                .position(|p| *p == stair_piece(probe.owner))
                .unwrap();
            let at = world(probe.expected);
            assert!(supports.contains(&ids[i]));
            assert!(!stair_hit(probe, Some((ids[pair::TOTAL], at)), &props, 100));
            assert!(stair_hit(probe, Some((ids[i], at)), &props, 100));
            assert!(!stair_hit(probe, None, &props, 100));
            assert!(!stair_hit(
                probe,
                Some((ids[(i + 1) % ids.len()], at)),
                &props,
                100
            ));
            assert!(!stair_hit(
                probe,
                Some((ids[i], [at[0] + 0.05, at[1], at[2]])),
                &props,
                100
            ));
        }
        let levels = [[53, 18, 33], [24, 3, 26], [24, 3, 34]].map(|total| Checks {
            passed: total,
            total,
        });
        assert!(pair_passed(
            &levels,
            pair::COUNTS,
            10,
            super::super::style::TOTAL
        ));
        let mut missed = pair::COUNTS;
        missed[stair_index(stair::Check::Guard)] -= 1;
        assert!(!pair_passed(
            &levels,
            missed,
            10,
            super::super::style::TOTAL
        ));
    }
}
