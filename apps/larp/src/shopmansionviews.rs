//! What a player who wants the most glass gets, room by room, as the desk
//! shows it.
use super::super::mansionplan::{
    Plan, RoomKind, WALL_HEIGHT,
    edit::{Edge, Layout, Windows},
};
use super::choice::Side;
use super::interior::{Feature, Furniture, RoomChoice};
use super::preview::{Missing, Shown, shown, tests::generated};
use super::{mm3, refit};

const KINDS: [RoomKind; 14] = [
    RoomKind::Library,
    RoomKind::Dining,
    RoomKind::Kitchen,
    RoomKind::Aquarium,
    RoomKind::Cinema,
    RoomKind::Vault,
    RoomKind::Living,
    RoomKind::Bedroom,
    RoomKind::Bathroom,
    RoomKind::Dressing,
    RoomKind::Study,
    RoomKind::Gym,
    RoomKind::Bar,
    RoomKind::Empty,
];

/// Whether a room ends at that outside wall.
fn touches(plan: &Plan, room: usize, side: Side) -> bool {
    let (r, house) = (plan.rooms[room].floor, plan.house);
    let gap = match side {
        Side::Street => r.min[1] - house.min[1],
        Side::Garden => r.max[1] - house.max[1],
        Side::Left => r.min[0] - house.min[0],
        Side::Right => r.max[0] - house.max[0],
    };
    gap.abs() < 0.01
}

/// Metres of glass which a room has in an outside wall, or None if it does not
/// reach that wall.
fn glass(s: &Shown, plan: &Plan, [level, room]: [usize; 2], side: Side) -> Option<f32> {
    let r = plan.rooms[room].floor;
    let (along, wall, end) = match side {
        Side::Street => (0, plan.house.min[1], r.min[1]),
        Side::Garden => (0, plan.house.max[1], r.max[1]),
        Side::Left => (1, plan.house.min[0], r.min[0]),
        Side::Right => (1, plan.house.max[0], r.max[0]),
    };
    if (wall - end).abs() > 0.01 {
        return None;
    }
    let across = 1 - along;
    let panes = s.storeys[level].glass.iter();
    let panes = panes.filter(|g| ((g[across] + g[across + 2]) * 0.5 - wall).abs() < 0.4);
    let long = panes.map(|g| g[along + 2].min(r.max[along]) - g[along].max(r.min[along]));
    Some(long.map(|v| v.max(0.)).sum())
}

fn plans(layouts: &[Layout]) -> Vec<Plan> {
    layouts.iter().map(|l| l.plan().unwrap()).collect()
}

/// Whoever chooses "Most" for a wall gets glass behind every room. Only a
/// vault, a cinema and an aquarium whose tank really stands there keep a wall
/// closed, and the desk knows which.
#[test]
fn the_most_glass_leaves_no_wall_closed_without_a_reason() {
    let started = std::time::Instant::now();
    let [mut open, mut closed, mut plain] = [[0; 14]; 3];
    // Every third room at an outside wall is an aquarium, and the others take
    // turns.
    let mut turn = 0..;
    let mut turn = || match turn.next().unwrap() {
        n if n % 3 == 0 => RoomKind::Aquarium,
        n => KINDS[(n - n / 3 - 1) % KINDS.len()],
    };
    for (seed, mut layouts) in generated() {
        for l in &mut layouts {
            l.windows = [Windows::Most; 4];
            let plan = l.plan().unwrap();
            for i in 0..l.rooms.len() {
                if !Side::ALL.iter().any(|s| touches(&plan, i, *s)) {
                    continue;
                }
                let was = l.rooms[i].room.spec.kind;
                let fits = (0..KINDS.len()).any(|_| {
                    l.rooms[i].room.spec.kind = turn();
                    l.plan().is_ok()
                });
                if !fits {
                    l.rooms[i].room.spec.kind = was;
                }
            }
        }
        let house = shown(&layouts);
        if house.refused.is_some() {
            continue;
        }
        for (level, plan) in plans(&layouts).iter().enumerate() {
            for (i, room) in plan.rooms.iter().enumerate() {
                for side in Side::ALL {
                    let Some(long) = glass(&house, plan, [level, i], side) else {
                        continue;
                    };
                    let kind = room.spec.kind;
                    let of = KINDS.iter().position(|k| *k == kind).unwrap();
                    let what = format!("seed {seed}: {kind:?} {level} {i} {side:?} {long}");
                    if house.closed.contains(&(level, i, side as usize)) {
                        // One without a place for its table has a small tank
                        // at the wall although there are no objects for more.
                        let bed = house.parts.iter().any(|p| {
                            let r = room.floor;
                            let at = [p.prop.at[0], p.prop.at[1]];
                            let on = (0..2).all(|i| r.min[i] < at[i] && at[i] < r.max[i]);
                            // The same marble is on the walls and the floors.
                            let up = p.prop.at[2] - level as f32 * WALL_HEIGHT;
                            let lies = p.prop.pitch == 0. && (0.3..1.2).contains(&up);
                            p.level == level && p.prop.model == mm3(refit::BED) && on && lies
                        });
                        let tank = bed || house.tanks.contains(&(level, i));
                        let why = match kind {
                            RoomKind::Vault | RoomKind::Cinema => true,
                            RoomKind::Aquarium => tank,
                            _ => false,
                        };
                        assert!(why && long < 0.05, "{what}");
                        closed[of] += 1;
                        continue;
                    }
                    if long > 0.3 {
                        open[of] += 1;
                        continue;
                    }
                    // The wall itself has no place for any then, as behind a
                    // garage or between a corner and a door.
                    let mut other = layouts.clone();
                    other[level].rooms[i].room.spec.kind = RoomKind::Study;
                    let study = shown(&other);
                    if study.refused.is_none() {
                        let there = glass(&study, plan, [level, i], side).unwrap();
                        assert!(there < 0.35, "{what}: {there} behind a study");
                        plain[of] += 1;
                    }
                }
            }
        }
    }
    println!(
        "open {open:?}, closed {closed:?}, no place {plain:?}, {:?}",
        started.elapsed()
    );
    for (kind, n) in KINDS.iter().zip(open) {
        assert!(n > 0 || *kind == RoomKind::Vault, "{kind:?}");
    }
    assert!([3, 4, 5].iter().all(|&i| closed[i] > 0), "{closed:?}");
}

/// Books do not need the walls beside the way in. A library with windows has
/// the same set as one without them. Where only that wall has a place for the
/// cases it stays closed, unless the player wants the most glass there.
#[test]
fn a_library_keeps_its_set_beside_windows() {
    let (mut seen, mut small) = ([0; 2], 0);
    for (seed, mut layouts) in generated().into_iter().step_by(2) {
        for l in &mut layouts {
            for p in &mut l.rooms {
                p.room.spec.kind = RoomKind::Library;
                p.choice = RoomChoice {
                    furniture: Furniture::Full,
                    ..Default::default()
                };
            }
        }
        if layouts.iter().any(|l| l.plan().is_err()) {
            continue;
        }
        let with = |to| {
            let mut l = layouts.clone();
            l.iter_mut().for_each(|l| l.windows = [to; 4]);
            shown(&l)
        };
        let [dark, auto, most] = [Windows::None, Windows::Auto, Windows::Most].map(with);
        if [&dark, &auto, &most].iter().any(|h| h.refused.is_some()) {
            continue;
        }
        for m in &auto.missing {
            if let Missing::Tight(..) | Missing::Space(..) = m {
                assert!(dark.missing.contains(m), "seed {seed}: {m:?}");
            }
        }
        for (level, plan) in plans(&layouts).iter().enumerate() {
            for i in 0..plan.rooms.len() {
                let sides = Side::ALL.into_iter().filter(|s| touches(plan, i, *s));
                let glass = |h: &Shown| -> Vec<f32> {
                    let long = |side| glass(h, plan, [level, i], side).unwrap();
                    sides.clone().map(long).collect()
                };
                let (some, all) = (glass(&auto), glass(&most));
                let less = some.iter().zip(&all).filter(|(a, b)| **a < **b - 0.2);
                let worse = [Missing::Space(level, i), Missing::Tight(level, i)];
                let has = |h: &Shown| worse.iter().any(|m| h.missing.contains(m));
                let kept = has(&most) && !has(&auto);
                let what = format!("seed {seed} {level} {i}: {some:?} {all:?}");
                assert_eq!(less.count(), usize::from(kept), "{what}");
                small += usize::from(kept);
                some.iter().for_each(|&a| seen[usize::from(a > 0.3)] += 1);
            }
        }
    }
    println!("walls of libraries without and with glass: {seen:?}, {small} closed for the books");
    assert!(seen[1] > 20 && small > 0, "{seen:?} {small}");
}

/// The wall which the player chose for the books stays closed for them. With
/// "Most" the glass goes first, and the desk says that the wall is taken.
#[test]
fn the_wall_chosen_for_the_books_holds_them() {
    let mut seen = [0; 2];
    for (seed, layouts) in generated().into_iter().step_by(2) {
        for (level, l) in layouts.iter().enumerate() {
            // One room of each floor.
            let n = l.rooms.len().max(1);
            for (i, p) in l
                .rooms
                .iter()
                .enumerate()
                .skip(seed as usize % n)
                .step_by(n)
            {
                let edges = [Edge::Front, Edge::Rear, Edge::Left, Edge::Right];
                for (side, edge) in Side::ALL.into_iter().zip(edges) {
                    let plan = layouts[level].plan().unwrap();
                    if edge == p.door_edge || !touches(&plan, i, side) {
                        continue;
                    }
                    let with = |to| {
                        let mut all = layouts.clone();
                        all[level].windows = [to; 4];
                        let own = &mut all[level].rooms[i];
                        own.room.spec.kind = RoomKind::Library;
                        own.choice = RoomChoice {
                            feature: Feature::On(edge),
                            ..Default::default()
                        };
                        let plan = all[level].plan().ok()?;
                        let house = shown(&all);
                        let long = glass(&house, &plan, [level, i], side)?;
                        house.refused.is_none().then_some((house, long))
                    };
                    let taken = Missing::Wall(level, i);
                    let what = format!("seed {seed} {level} {i} {side:?}");
                    if let Some((house, long)) = with(Windows::Auto) {
                        assert!(long < 0.05, "{what}: {long}");
                        seen[0] += usize::from(!house.missing.contains(&taken));
                    }
                    if let Some((house, long)) = with(Windows::Most) {
                        assert!(!house.closed.contains(&(level, i, side as usize)), "{what}");
                        seen[1] += usize::from(long > 0.3 && house.missing.contains(&taken));
                    }
                }
            }
        }
    }
    println!("walls with books, and with glass instead: {seen:?}");
    assert!(seen.iter().all(|&n| n > 5), "{seen:?}");
}
