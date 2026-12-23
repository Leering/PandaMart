//! Rules which hold for every house a player can draw, checked on drawings
//! from a fixed sequence. A failure names the seed.
use super::super::Role;
use super::super::mansionplan::{
    Attachment, Axis, Design, Door, Drive, Entrance, FrontDoor, GarageSpec, Plan, Rect, Roof,
    RoomDoor, RoomKind, Side,
    edit::{Edge, Layout},
    reef::{self, Size},
    shaft::Make,
    walls,
};
use super::budget::Want;
use super::house::{Caps, Choices, FULL, House, resolve, tests::control};
use super::{
    Extra, MAX_CLOSED, MAX_PIECES, ORIGIN, WALL_HEIGHT, cloth, explicit, facade, floor, furnish,
    jamb, kerb, mm3, rooms, sheet, ship,
    site::{self, Site},
    style, well, world,
};
use std::ops::RangeInclusive;

const HOUSES: usize = 60;

/// Script objects in use which leave exactly `n` for a house.
pub(super) fn leaving(n: i32) -> Caps {
    Caps {
        pool: Some((400 - super::super::RESERVE_FOR_GAME - n, 400)),
        glazing: true,
        models: false,
        alone: false,
        down: 0,
        most: super::models::Most::USUAL,
    }
}

/// With stairs and the furniture of the surveys. `fitting` has the same rules
/// for the styled rooms.
fn climbed() -> Choices {
    Choices {
        flat: false,
        ..Choices::surveyed()
    }
}

fn raised(plans: &[Plan], caps: Caps) -> Result<House, String> {
    resolve(plans, climbed(), Site::SURVEY, caps)
}

/// Two houses of the same pieces in the same order. Only the steel stairs have
/// their rail on the same side in a mirrored one, and their 12 pieces without the
/// glass on the upper floor lie around their own middle.
pub(super) fn alike(a: &House, b: &House) -> bool {
    let shared = |h: &House, of: &House| -> Vec<Extra> {
        let all = h.shell.pieces.iter().copied();
        all.filter(|p| of.shell.pieces.contains(p)).collect()
    };
    let steel = |h: &House| {
        let shafts = h.shell.climb.shafts.iter();
        shafts.filter(|s| s.make == Make::Ship).count()
    };
    let own = if a.stand.mirrored == b.stand.mirrored {
        0
    } else {
        12 * steel(a)
    };
    let kept = shared(a, b);
    kept == shared(b, a)
        && [a, b]
            .iter()
            .all(|h| h.shell.pieces.len() == kept.len() + own)
}

/// Numbers of Lehmer's generator, the same on every machine.
pub(super) struct Dice(pub u64);

impl Dice {
    pub(super) fn roll(&mut self, n: u64) -> u64 {
        self.0 = self.0 * 48_271 % 0x7fff_ffff;
        self.0 / 7 % n
    }

    pub(super) fn pick<T: Copy>(&mut self, from: &[T]) -> T {
        from[self.roll(from.len() as u64) as usize]
    }
}

pub(super) type Floor = Vec<super::super::mansionplan::edit::Placement>;

/// One try at a house. Most rooms stand in a corner, some against a wall.
pub(super) fn sketch(d: &mut Dice) -> (Layout, Vec<Floor>) {
    let garage = GarageSpec {
        side: d.pick(&[Side::Left, Side::Right]),
        attachment: d.pick(&[Attachment::Attached, Attachment::Detached]),
        drive: d.pick(&[Drive::Front, Drive::OuterSide]),
        bays: 2 + d.roll(3) as u8,
        depth_m: 10 + d.roll(4) as u8,
    };
    let survey = d.roll(4) == 0;
    let [w, h] = if survey {
        [28, 18]
    } else {
        [14 + 2 * d.roll(9) as u8, 10 + d.roll(9) as u8]
    };
    let mut l = Layout::blank(w, h, garage);
    if !survey {
        l.front = d.pick(&[FrontDoor::Pivot, FrontDoor::Double, FrontDoor::Sliding]);
        l.front_x = d.roll(9) as f32 * 0.5 - 2.;
        l.garden_x = d.roll(9) as f32 * 0.5 - 2.;
        l.roof = d.pick(&[
            Roof::Flat,
            Roof::Gable { rise_m: 3 },
            Roof::Hip { rise_m: 2 },
        ]);
    }
    let floors = (0..1 + d.roll(2)).map(|_| storey(d, &mut l)).collect();
    l.rooms.clear();
    (l, floors)
}

/// Rooms of one floor. A room which cannot stand is left out.
pub(super) fn storey(d: &mut Dice, l: &mut Layout) -> Floor {
    use RoomKind::*;
    let source = Layout::from_design(&Design::default()).unwrap();
    let mut rooms = Vec::new();
    for i in 0..d.roll(5) as usize {
        let mut p = source.rooms[i];
        p.room.spec.kind = d.pick(&[
            Living, Dining, Kitchen, Bedroom, Study, Library, Cinema, Aquarium, Aquarium, Bathroom,
            Empty,
        ]);
        p.room.spec.door = d.pick(&[RoomDoor::Single, RoomDoor::Double]);
        let size = [4 + d.roll(6), 4 + d.roll(5)].map(|v| v as f32);
        let min = [0, 1].map(|a| {
            let [lo, hi] = [l.house.min[a], l.house.max[a] - size[a]];
            let middle = ((lo + hi) * 0.5).round();
            d.pick(&[lo, hi, lo, hi, middle])
        });
        p.room.floor = Rect::between(min, [min[0] + size[0], min[1] + size[1]]);
        p.door_edge = d.pick(&[Edge::Left, Edge::Right, Edge::Front]);
        p.offset_m = d.pick(&[0., 0., 0.5]);
        l.rooms = rooms.clone();
        l.rooms.push(p);
        if l.plan().is_ok() {
            rooms.push(p);
        }
    }
    rooms
}

pub(super) fn drawn(l: &Layout, floors: &[Floor]) -> Option<Vec<Plan>> {
    floors
        .iter()
        .enumerate()
        .map(|(level, rooms)| {
            let mut l = l.clone();
            l.upstairs = level > 0;
            l.rooms.clone_from(rooms);
            l.plan().ok()
        })
        .collect()
}

/// The same drawing made on the other side of the board.
pub(super) fn reflected(l: &Layout, floors: &[Floor]) -> (Layout, Vec<Floor>) {
    let mut l = l.clone();
    l.garage.side = match l.garage.side {
        Side::Left => Side::Right,
        Side::Right => Side::Left,
    };
    l.front_x = 0. - l.front_x;
    l.garden_x = 0. - l.garden_x;
    let mut floors = floors.to_vec();
    for p in floors.iter_mut().flatten() {
        let r = p.room.floor;
        p.room.floor = Rect::between([0. - r.max[0], r.min[1]], [0. - r.min[0], r.max[1]]);
        match p.door_edge {
            Edge::Left => p.door_edge = Edge::Right,
            Edge::Right => p.door_edge = Edge::Left,
            _ => p.offset_m = 0. - p.offset_m,
        }
    }
    (l, floors)
}

pub(super) struct Drawing {
    pub seed: u64,
    pub layout: Layout,
    pub floors: Vec<Floor>,
    pub plans: Vec<Plan>,
}

pub(super) fn drawings() -> Vec<Drawing> {
    let out: Vec<_> = (1..2_000)
        .filter_map(|seed| {
            let (layout, floors) = sketch(&mut Dice(seed * 7_919));
            let plans = drawn(&layout, &floors)?;
            Some(Drawing {
                seed,
                layout,
                floors,
                plans,
            })
        })
        .take(HOUSES)
        .collect();
    assert_eq!(out.len(), HOUSES);
    out
}

/// Stone, glass or a partition across an opening, from the ankle to 2.3 m.
/// Marble at a doorway may narrow it by a hand's breadth.
pub(super) fn blocked(h: &House) -> Option<Entrance> {
    let boxes: Vec<_> = h
        .shell
        .pieces
        .iter()
        // `the_front_door_stands_open_and_clear` looks at its leaves.
        .filter(|p| p.model != mm3(sheet::DOOR))
        .filter_map(|p| Some((p, facade::bounds(p)?.1)))
        .collect();
    // The doors of the garage are closed but let a car through.
    let shut = |p: &Extra| {
        let of = [sheet::PLASTER, sheet::TIMBER];
        !p.collision && of.iter().any(|m| p.model == mm3(m))
    };
    for (level, plan) in h.plans.iter().enumerate() {
        let base = level as f32 * WALL_HEIGHT;
        for way in &plan.doors {
            let s = way.span;
            let i = usize::from(s.axis == Axis::Y);
            let vehicle = matches!(way.entrance, Entrance::Vehicle(_));
            let hit = boxes.iter().any(|(p, [a, b])| {
                !(vehicle && shut(p))
                    && a[i] < s.high - 0.13
                    && b[i] > s.low + 0.13
                    && a[1 - i] < s.at + 0.05
                    && b[1 - i] > s.at - 0.05
                    && a[2] < base + 2.3
                    && b[2] > base + 0.15
            });
            if hit {
                return Some(way.entrance);
            }
        }
    }
    None
}

#[test]
fn any_drawing_stays_within_its_limits_and_keeps_its_doors_open() {
    limits(Choices::surveyed());
}

#[test]
fn any_drawing_with_stairs_stays_within_its_limits_and_keeps_its_doors_open() {
    limits(climbed());
}

fn limits(choices: Choices) {
    let (mut built, mut sets, mut dropped) = (0, 0, 0);
    for d in drawings() {
        let seed = d.seed;
        let caps = leaving(MAX_CLOSED as i32);
        let h = match resolve(&d.plans, choices, Site::SURVEY, caps) {
            Ok(h) => h,
            // Whether the stairs fit is tested with them.
            Err(e) if !choices.flat && e.starts_with("floor ") => continue,
            // Refused as a whole, and only for this. The walls need more
            // space between a door and a crossing wall than the board asks.
            Err(e) => {
                let why = "Move the doorway farther from the crossing wall.";
                assert_eq!(e, why, "seed {seed}");
                continue;
            }
        };
        built += 1;
        let s = &h.shell;
        let count = s.pieces.len();
        assert!(count <= MAX_CLOSED, "seed {seed}");
        assert!(h.lights.len() <= 24, "seed {seed}");
        assert_eq!(blocked(&h), None, "seed {seed}");
        let sound = h.sound.as_ref().unwrap();
        assert!(sound.roofed[1] > 100 && sound.roofed[0] == sound.roofed[1]);
        assert!(sound.bare[1] > 5_000 && sound.bare[0] == 0);
        assert!(sound.grounded[1] > 50 && sound.grounded[0] == sound.grounded[1]);
        for (level, [street, garden, ..]) in sound.glass.iter().enumerate() {
            assert!(*street > 0.10, "seed {seed} floor {level}: street {street}");
            assert!(*garden > 0.10, "seed {seed} floor {level}: garden {garden}");
        }

        // The steps of stone at the foot of steel stairs.
        let step = |p: &Extra| {
            let [a, b] = facade::bounds(p).unwrap().1;
            let shafts = s.climb.shafts.iter().enumerate();
            shafts
                .filter(|(_, s)| s.make == Make::Ship)
                .any(|(level, s)| {
                    let run = s.size().run;
                    let foot = s.rect([-0.95, 0.95], [run - 1.3, run + 0.005]);
                    (0..2).all(|i| foot.min[i] < a[i] && b[i] < foot.max[i])
                        && b[2] < level as f32 * WALL_HEIGHT + 0.6
                })
        };
        let placed: Vec<_> = s.pieces.iter().map(|p| h.stand.piece(p)).collect();
        for (i, p) in placed.iter().enumerate() {
            let numbers = [p.tilt, p.pitch, p.heading, p.scale];
            assert!(p.at.iter().chain(&numbers).all(|v| v.is_finite()));
            assert!(p.scale > 0., "seed {seed}");
            assert!(
                !placed[..i]
                    .iter()
                    .any(|q| q.model == p.model && q.at == p.at),
                "seed {seed}: two pieces at {:?}",
                p.at
            );
            // Of the glass and the stone only what stands stops the player,
            // and what they walk on. A ceiling does not.
            if p.collision && sheet::stops(p.model) {
                let [a, b] = facade::bounds(p).unwrap().1;
                let floor = (0..h.plans.len()).any(|l| {
                    let base = l as f32 * WALL_HEIGHT;
                    (b[2] - base).abs() < 0.03
                });
                let step = step(&s.pieces[i]);
                assert!(b[2] - a[2] > 1. || floor || step, "seed {seed}");
            }
        }

        // The features account for every object.
        let sum: usize = h.features.iter().map(|f| f.objects).sum();
        assert_eq!(sum, count, "seed {seed}");

        // Every room has the whole of one of its sets or nothing.
        for f in &h.features {
            let Some(Want::Room(level, i)) = f.want else {
                continue;
            };
            let (plan, room) = (&h.plans[level], &h.plans[level].rooms[i]);
            let panels = walls::panels(plan).unwrap();
            let mine: Vec<_> = s
                .furnishings
                .iter()
                .filter(|set| set[0].level == level && set[0].within(room.floor))
                .collect();
            if f.refused.is_some() {
                assert!(mine.is_empty(), "seed {seed}");
                dropped += 1;
                continue;
            }
            assert_eq!(mine.len(), 1, "seed {seed}");
            sets += 1;
            assert!(f.lights > 0, "seed {seed}: dark {:?}", room.spec.kind);
            assert!(mine[0].iter().all(|p| s.pieces.contains(&p.prop)));
            let whole = [Size::Table, Size::One, Size::Full].iter().any(|&size| {
                let tank = furnish::fitted_tank(plan, room, &panels, size);
                let set = furnish::sized_set(plan, room, &panels, level, tank);
                set.is_some_and(|set| {
                    // The bowl on a dining table comes on top.
                    let n = mine[0].len();
                    (n == set.len() || n == set.len() + 1)
                        && set.iter().zip(mine[0]).all(|(a, b)| {
                            // Oak lifts the furniture on it.
                            a.name == b.name && a.prop.at[..2] == b.prop.at[..2]
                        })
                })
            });
            assert!(whole, "seed {seed}: part of a {:?}", room.spec.kind);
        }
    }
    // The sequence has to exercise the rules.
    assert!(built >= HOUSES / 2, "{built} houses");
    // Stairs take the objects of some rooms.
    let most = if choices.flat { 40 } else { 35 };
    assert!(
        sets >= most && dropped >= 5,
        "{sets} sets, {dropped} dropped"
    );
}

#[test]
fn a_drawing_and_its_reflection_give_the_same_house() {
    let mut both = 0;
    for d in drawings().into_iter().step_by(3) {
        let seed = d.seed;
        let (layout, floors) = reflected(&d.layout, &d.floors);
        let other = drawn(&layout, &floors).unwrap_or_else(|| panic!("seed {seed}"));
        for (a, b) in d.plans.iter().zip(&other) {
            let mut m = a.mirrored().unwrap();
            // The free floor is cut from left to right, so its parts differ.
            m.halls.clone_from(&b.halls);
            assert_eq!(m, *b, "seed {seed}");
            assert_eq!(a.mirrored().unwrap().mirrored().unwrap(), *a, "seed {seed}");
        }
        let caps = leaving(MAX_CLOSED as i32);
        match (raised(&d.plans, caps), raised(&other, caps)) {
            (Ok(a), Ok(b)) => {
                both += 1;
                assert_ne!(a.stand.mirrored, b.stand.mirrored);
                assert!(alike(&a, &b), "seed {seed}");
                assert_eq!(a.lights, b.lights, "seed {seed}");
                // On the ground each middle lies across the axis from its twin.
                for p in &a.shell.pieces {
                    let ends = [&a, &b].map(|h| facade::around_pose(&h.stand.piece(p)));
                    if let [Some((_, [a, b])), Some((_, [c, d]))] = ends {
                        assert!((a[0] + b[0] + c[0] + d[0]).abs() < 0.01, "seed {seed}");
                        assert!((a[1] + b[1] - c[1] - d[1]).abs() < 0.01, "seed {seed}");
                    }
                }
            }
            (Err(a), Err(b)) => assert_eq!(a, b, "seed {seed}"),
            _ => panic!("seed {seed}: only one side can be built"),
        }
    }
    assert!(both >= HOUSES / 6);
}

/// Every house is tried from its shell alone up to all of its furniture. With
/// the large panes many are complete with 100 objects.
#[test]
fn a_larger_budget_never_costs_a_more_important_group() {
    [false, true].into_iter().for_each(budgets);
}

fn budgets(models: bool) {
    const PACE: usize = 10;
    let leaving = |n: i32| Caps {
        models,
        ..leaving(n)
    };
    let mut houses = 0;
    for d in drawings().into_iter().step_by(4) {
        let Ok(most) = raised(&d.plans, leaving(240)) else {
            continue;
        };
        houses += 1;
        let [shell, all] = [most.features[0].objects, most.objects(models)];
        let (mut before, mut traded): (Option<House>, _) = (None, 0);
        for spare in (shell / PACE * PACE..=all.next_multiple_of(PACE)).step_by(PACE) {
            let Ok(h) = raised(&d.plans, leaving(spare as i32)) else {
                assert!(before.is_none(), "seed {} at {spare}", d.seed);
                continue;
            };
            assert!(h.objects(models) <= spare);
            if let Some(old) = &before {
                assert_eq!(old.features.len(), h.features.len());
                let full = |f: &super::house::Feature| f.refused == Some(FULL);
                let change = old
                    .features
                    .iter()
                    .zip(&h.features)
                    .find(|(a, b)| full(a) != full(b));
                if let Some((small, large)) = change {
                    traded += 1;
                    assert!(
                        full(small) && !full(large),
                        "seed {} at {spare}: lost {:?}",
                        d.seed,
                        large.want
                    );
                }
            }
            before = Some(h);
        }
        println!("seed {}: {shell} to {all}, {traded} trades", d.seed);
        // The first budget which holds the shell has room for less than PACE
        // more, so a house with more furniture than that has to trade.
        assert!(traded > 0 || all - shell <= PACE, "seed {}", d.seed);
        // And the last one leaves nothing out which 240 have room for.
        assert_eq!(before.unwrap().objects(models), all, "seed {}", d.seed);
    }
    assert!(houses > 5, "{houses}");
}

fn kinds(plans: &mut [Plan], room: usize, floor: Rect) -> Option<reef::Display> {
    let plan = &mut plans[1];
    plan.rooms[room].floor = floor;
    reef::display(plan, &plan.rooms[room])
}

#[test]
fn an_aquarium_steps_down_before_it_is_dropped() {
    // A tank wall of 10 m, which takes two cases.
    let garage = Design::default().garage;
    let mut l = Layout::blank(28, 18, garage);
    let ground = l.plan().unwrap();
    l.upstairs = true;
    let mut room = Layout::from_design(&Design::default()).unwrap().rooms[0];
    room.room.floor = Rect::between([-14., 8.], [-6., 18.]);
    room.room.spec.kind = RoomKind::Aquarium;
    room.room.spec.door = RoomDoor::Double;
    room.door_edge = Edge::Right;
    room.offset_m = 0.;
    l.rooms.push(room);
    let mut plans = vec![ground, l.plan().unwrap()];
    let floor = plans[1].rooms[0].floor;
    assert_eq!(kinds(&mut plans, 0, floor).unwrap().tank.count, 2);

    // Stairs would take the objects of the second case.
    let choices = Choices {
        flat: true,
        ..climbed()
    };
    let mut seen = Vec::new();
    for spare in (90..=240).rev().step_by(2) {
        let Ok(h) = resolve(&plans, choices, Site::SURVEY, leaving(spare)) else {
            continue;
        };
        let cases = h
            .shell
            .furnishings
            .iter()
            .flatten()
            .filter(|p| p.name == reef::TANK)
            .count();
        let step = match (h.shell.furnishings.len(), h.shell.tanks.first()) {
            (0, _) => 0,
            (_, None) => 1,
            (_, Some((.., d))) => {
                assert_eq!(cases, d.tank.count);
                // One case stands in the middle, closed at both ends.
                assert!(d.tank.count == 2 || d.width < 6.02);
                1 + d.tank.count
            }
        };
        if seen.last() != Some(&step) {
            seen.push(step);
        }
    }
    // With still less the windows go too, which can make space for it again.
    assert_eq!(seen[..4], [3, 2, 1, 0]);
}

#[test]
fn the_survey_house_with_its_garage_on_the_left_keeps_everything() {
    let caps = super::house::tests::GAME;
    let raised = |plans: &[Plan], caps| resolve(plans, Choices::surveyed(), Site::SURVEY, caps);
    let right = raised(&control(), caps).unwrap();
    let left: Vec<_> = control().iter().map(|p| p.mirrored().unwrap()).collect();
    assert!(left[0].garage.floor.max[0] <= left[0].house.min[0]);
    let h = raised(&left, caps).unwrap();
    assert!(h.stand.mirrored);
    // The door check has to see one wall panel moved into the entrance.
    let mut shut = raised(&left, caps).unwrap();
    assert_eq!(blocked(&shut), None);
    let wall = |p: &&mut super::Extra| {
        facade::bounds(p)
            .is_some_and(|(_, [a, b])| a[2].abs() < 0.1 && b[2] > 3. && p.heading == 0.)
    };
    let panel = shut.shell.pieces.iter_mut().find(wall).unwrap();
    panel.at[..2].copy_from_slice(&ORIGIN[..2]);
    assert!(matches!(blocked(&shut), Some(Entrance::Front(_))));
    assert_eq!(h.shell.pieces, right.shell.pieces);
    // The side windows are on the right-hand wall now.
    let x = h.stand.point([ORIGIN[0] - 14., ORIGIN[1], ORIGIN[2]])[0];
    assert_eq!(x, ORIGIN[0] + 14.);
}

#[test]
fn a_floor_too_many_is_named() {
    let mut plans = control();
    let top = plans[1].clone();
    plans.extend(vec![top; 8]);
    let Err(e) = raised(&plans, leaving(MAX_CLOSED as i32)) else {
        panic!("ten floors of 28 by 18 m");
    };
    let named = (3..=10).any(|n| {
        e.starts_with(&format!(
            "floor {n}: the finished shell with its stairs needs "
        ))
    });
    assert!(named, "{e}");
    // Too few free objects in the game's own table is another matter.
    let Err(e) = raised(&control(), leaving(40)) else {
        panic!("a house from 40 objects");
    };
    assert!(e.starts_with("insufficient script pool"), "{e}");
}

/// Stone underfoot carries the player to within 5 cm of its edge, and nobody
/// walks into it from outside. All four styles take turns.
#[test]
fn every_floor_is_solid_up_to_its_edge() {
    use super::choice::{Exterior, Style};
    let (mut points, mut rays, mut joints) = (0, 0, 0);
    let (mut worst, mut deepest, mut most) = (0f32, 0f32, [0; 2]);
    for d in drawings() {
        let seed = d.seed;
        let choices = Choices {
            exterior: Exterior::styled(Style::ALL[seed as usize % Style::ALL.len()]),
            ..Choices::surveyed()
        };
        let caps = leaving(MAX_CLOSED as i32);
        let Ok(h) = resolve(&d.plans, choices, Site::SURVEY, caps) else {
            continue;
        };
        let boxes: Vec<_> = h
            .shell
            .pieces
            .iter()
            .filter_map(|p| Some((p, facade::bounds(p)?.1)))
            .collect();
        let carries = |p: &Extra| {
            let known = sheet::stops(p.model) || p.model == mm3(floor::MODEL);
            explicit(p).collision && known
        };
        for level in 0..h.plans.len() {
            let base = level as f32 * WALL_HEIGHT;
            let flat = |[a, b]: &[[f32; 3]; 2]| b[2] - a[2] < 1.3 && (b[2] - base).abs() < 0.03;
            let solid: Vec<_> = boxes
                .iter()
                .filter(|(p, b)| flat(b) && carries(p))
                .collect();
            for (_, [a, b]) in boxes
                .iter()
                .filter(|(p, q)| flat(q) && p.role == Role::Finish)
            {
                let ends = [0, 1].map(|i| [a[i] + kerb::GIVE, b[i] - kerb::GIVE]);
                let n = ends.map(|[lo, hi]| ((hi - lo) / 0.5).ceil().max(1.) as usize);
                for (x, y) in (0..=n[0]).flat_map(|x| (0..=n[1]).map(move |y| (x, y))) {
                    let at = |i: usize, s: usize| {
                        ends[i][0] + (ends[i][1] - ends[i][0]) * s as f32 / n[i] as f32
                    };
                    let q = [at(0, x), at(1, y)];
                    let on = |[a, b]: &[[f32; 3]; 2]| (0..2).all(|i| a[i] <= q[i] && q[i] <= b[i]);
                    points += 1;
                    if !solid.iter().any(|(_, b)| on(b)) {
                        let far = solid.iter().map(|(_, [a, b])| {
                            let by = |i: usize| (a[i] - q[i]).max(q[i] - b[i]).max(0.);
                            by(0).hypot(by(1))
                        });
                        let far = far.fold(f32::INFINITY, f32::min);
                        if far > worst {
                            println!(
                                "seed {seed} floor {level}: {q:.2?} is {far:.3} m from the deck"
                            );
                            worst = far;
                        }
                    }
                }
            }
        }
        // The rays of the survey, on the same boxes.
        let mine = kerb::kerbs(&h.shell);
        let floors = h.plans.len();
        assert!(
            mine.len() >= 12 + 8 * (floors - 1),
            "seed {seed}: {} rays",
            mine.len()
        );
        // The base goes on from the white edge to below the lowest ground.
        let all = mine.iter().flat_map(|k| [Some(*k), k.lowest()]).flatten();
        for k in all {
            let solid = boxes.iter().filter(|(p, _)| carries(p));
            let hits = solid.filter_map(|(_, b)| kerb::meets(k.ray, *b));
            let t = hits.fold(f32::INFINITY, f32::min);
            assert!(t <= 1., "seed {seed}: {k:?} meets nothing solid");
            let at = std::array::from_fn(|i| k.ray[0][i] + (k.ray[1][i] - k.ray[0][i]) * t);
            assert!(k.met(world(at), 0.), "seed {seed}: {k:?} stopped at {at:?}");
        }
        rays += mine.len();
        // The survey looks at every floor and over every joint in it.
        let feet = kerb::feet(&h.shell);
        for f in &feet {
            let here = boxes.iter().filter(|(p, [a, b])| {
                carries(p)
                    && (b[2] - f.top).abs() < 0.05
                    && (0..2).all(|i| a[i] <= f.at[i] && f.at[i] <= b[i])
            });
            let top = here.map(|(_, b)| b[1][2]).fold(f32::NEG_INFINITY, f32::max);
            // The plaster itself is up to 2 mm off.
            let under = f.top - top;
            assert!(
                (-0.001..kerb::SINK - 0.004).contains(&under),
                "seed {seed}: {f:?} {under}"
            );
            deepest = deepest.max(under);
        }
        let free = feet.iter().filter(|f| !f.tight).count();
        most = [most[0].max(free), most[1].max(feet.len() - free)];
        // An open leaf of the front door stands at an angle in its box.
        let upright: Vec<_> = boxes
            .iter()
            .filter(|(p, [a, b])| b[2] - a[2] > 2. && p.model != mm3(sheet::DOOR))
            .collect();
        for (i, d) in h.shell.decks.iter().enumerate() {
            // Walls take none of the places away which a floor had with them.
            let mine = feet.iter().filter(|f| f.deck == i);
            let pairs = 2 * mine.clone().filter(|f| f.across).count();
            let free: Vec<_> = mine.filter(|f| !f.tight).collect();
            let least = kerb::grid(d.seen, 4).len() + pairs;
            assert!(
                free.len() >= least,
                "seed {seed}: {} of {least}",
                free.len()
            );
            for f in free {
                let within = |(_, [a, b]): &&&(&Extra, [[f32; 3]; 2])| {
                    (a[2]..b[2]).contains(&(d.top + 1.))
                        && (0..2).all(|i| a[i] < f.at[i] && f.at[i] < b[i])
                };
                assert!(upright.iter().find(within).is_none(), "seed {seed}: {f:?}");
            }
        }
        joints += feet.iter().filter(|f| f.across && !f.tight).count();
    }
    println!("carries {deepest:.3} m under the stone one sees at most, {most:?} looks");
    assert!(worst == 0., "stone reaches {worst:.3} m too far");
    assert!(
        points > 400_000 && rays > 2_000 && joints > 1_000,
        "{points} points, {rays} rays, {joints} joints"
    );
}

/// Under the dark floor of one room in a pale house the sheet of the house
/// carries the player, less than 2 cm lower and never higher, because no leaf of
/// a room is solid. The control house has no objects left for such a floor.
#[test]
fn a_dark_floor_in_a_pale_house_carries() {
    use super::choice::Style;
    use super::sheet::Stone;
    let plans = super::fitting::compact();
    let mut looks = 0;
    for (level, plan) in plans.iter().enumerate() {
        for i in 0..plan.rooms.len() {
            let mut choices = Choices::styled(Some(Style::WarmModern), Default::default());
            let mut dark = choices.interior.room(level, i);
            dark.style = Some(Style::DarkClub);
            assert!(choices.interior.set_room(level, i, dark));
            let h = resolve(&plans, choices, Site::SURVEY, leaving(MAX_CLOSED as i32)).unwrap();
            let base = level as f32 * WALL_HEIGHT;
            let near = |z: f32| (z - base).abs() < 0.1;
            let solid = h.shell.pieces.iter().filter(|p| explicit(p).collision);
            let solid = solid.filter_map(|p| Some(facade::bounds(p)?.1));
            let solid: Vec<_> = solid.filter(|b| near(b[1][2])).collect();
            for f in kerb::feet(&h.shell) {
                let dark = f.stone == mm3(Stone::Grey.broad());
                if h.shell.decks[f.deck].level != level || !dark || f.tight {
                    continue;
                }
                let on = |[a, b]: &&[[f32; 3]; 2]| {
                    (0..2).all(|i| a[i] <= f.at[i] && f.at[i] <= b[i])
                };
                let top = solid.iter().filter(on).map(|b| b[1][2]);
                let under = f.top - top.fold(f32::NEG_INFINITY, f32::max);
                // Against the middle height of the uneven stone, as the survey. The
                // sheet itself is up to 2 mm off in the game.
                assert!(
                    (0.0..kerb::SINK - 0.002).contains(&under),
                    "{level} {i}: {f:?} {under}"
                );
                looks += 1;
            }
        }
    }
    assert!(looks > 20, "{looks}");
}

/// The builder takes 2 mm for a touch (`patch`), and the blinds of one ceiling
/// are up to 0.12 % smaller than planned, 5 mm at the edge of a broad one.
const TOUCH: f32 = 0.007;

/// The boxes of the blinds in every style. A lamp may not hang in one,
/// and none may cut the head of a door or a wall tank.
#[test]
fn the_boxes_of_the_blinds_are_clear_of_lamps_and_doors() {
    // A blind as long as this house, 27.6 m between its glass, is 13.4 m wide,
    // so two cover its 17.6 m. Where a lamp of the style hangs in the way of
    // their boxes, two by two do it. Around the stairs there is one on each
    // side, and two on the two sides that are longer than the stairs.
    let houses = [
        (1, false, 2..=4),
        (2, true, 2 + 2..=4 + 4),
        (2, false, 2 + 4..=4 + 6),
    ];
    for (floors, flat, blinds) in houses {
        let mut high = 0;
        for style in super::choice::Style::ALL {
            let choices = Choices {
                flat,
                ..Choices::styled(Some(style), Default::default())
            };
            let plans = &control()[..floors];
            let h = resolve(plans, choices, Site::SURVEY, leaving(225)).unwrap();
            high += clear_of_blinds(&h, &blinds);
        }
        // The chandeliers. One floor alone needs none and has more, and the
        // stairs leave both rooms upstairs their lamp, but no more.
        assert!(high >= 6, "{high} on {floors} floors");
    }
}

/// Checks one house and counts what hangs under its ceilings.
fn clear_of_blinds(h: &House, blinds: &RangeInclusive<usize>) -> usize {
    let blind = mm3(sheet::BLIND);
    let boxed = |p: &Extra| facade::bounds(p).map(|b| b.1).or_else(|| rooms::bounds(p));
    let mut boxes = Vec::new();
    for p in h.shell.pieces.iter().filter(|p| p.model == blind) {
        let [a, b] = boxed(p).unwrap();
        // One along each long side, 5.36 m of 2.6 m. Its width is by eye.
        let (wide, i) = (0.06 * p.scale, usize::from(b[0] - a[0] > b[1] - a[1]));
        let (mut low, mut high) = ([a, b], [a, b]);
        low[1][i] = a[i] + wide;
        high[0][i] = b[i] - wide;
        boxes.extend([low, high]);
        // Nobody stands on one or runs into it.
        assert!(!explicit(p).collision, "{p:?}");
    }
    let laid = boxes.len() / 2;
    assert!(blinds.contains(&laid), "{laid} of {blinds:?}");
    let cuts = |a: [f32; 3], b: [f32; 3]| {
        let cut =
            |[c, d]: &&[[f32; 3]; 2]| (0..3).all(|i| a[i] + TOUCH < d[i] && c[i] + TOUCH < b[i]);
        boxes.iter().find(cut)
    };
    let mut high = 0;
    for p in &h.shell.pieces {
        // Not the stone and the glass of the house.
        let Some([a, b]) = rooms::bounds(p) else {
            continue;
        };
        if facade::bounds(p).is_some() {
            continue;
        }
        high += usize::from(b[2].rem_euclid(WALL_HEIGHT) > 3.3);
        let base = (a[2] / WALL_HEIGHT).floor() * WALL_HEIGHT;
        let [a, b] = cloth::at_ceiling([a, b], base);
        let cut = cuts(a, b);
        assert!(cut.is_none(), "{:x} {a:.2?} {b:.2?} in {cut:.2?}", p.model);
    }
    for (l, plan) in h.plans.iter().enumerate() {
        let vehicle = |d: &&Door| matches!(d.entrance, Entrance::Vehicle(_));
        for d in plan.doors.iter().filter(|d| !vehicle(d)) {
            // As far as a leaf of it swings, up to its head.
            let i = usize::from(d.span.axis == Axis::Y);
            let base = l as f32 * WALL_HEIGHT;
            let (mut a, mut b) = ([0.; 3], [0.; 3]);
            (a[i], b[i]) = (d.span.low, d.span.high);
            (a[1 - i], b[1 - i]) = (d.span.at - 0.2, d.span.at + 0.2);
            (a[2], b[2]) = (base, base + 3.5);
            let cut = cuts(a, b);
            assert!(cut.is_none(), "{:?} under {cut:.2?}", d.entrance);
        }
    }
    high
}

/// The cloth of every ceiling closes it from glass to glass, and no box of a
/// blind meets a lamp or a door.
#[test]
fn a_smooth_ceiling_covers_every_floor() {
    let blind = mm3(sheet::BLIND);
    // Floors, their blinds and the most of one: whole ceilings, then those with
    // an opening for the stairs.
    let mut hung = [[0; 3]; 2];
    let (mut houses, mut met) = (0, 0);
    let drawn = drawings()
        .into_iter()
        .map(|d| (format!("seed {}", d.seed), d.plans));
    for (name, plans) in drawn.chain([("control".to_owned(), control())]) {
        let Ok(h) = resolve(&plans, Choices::default(), Site::SURVEY, leaving(225)) else {
            continue;
        };
        houses += 1;
        for (level, plan) in h.plans.iter().enumerate() {
            let base = level as f32 * WALL_HEIGHT;
            let here = |[a, b]: &[[f32; 3]; 2]| a[2] > base + 2.5 && b[2] < base + 5.5;
            let blinds: Vec<_> = h
                .shell
                .pieces
                .iter()
                .filter(|p| p.model == blind)
                .filter_map(|p| Some((p.scale, facade::bounds(p)?.1)))
                .filter(|(_, b)| here(b))
                .collect();
            // Only the stairs go through it.
            let hole = h.shell.climb.shafts.get(level).map(|s| {
                let cut = well::cut(s.make);
                s.rect([-cut.side(), cut.side()], [cut.lip, cut.end()])
            });
            let [floors, all, most] = &mut hung[usize::from(hole.is_some())];
            *floors += 1;
            *all += blinds.len();
            *most = blinds.len().max(*most);
            let r = super::envelope::grown(plan.house, [-0.55; 4]);
            let n = [0, 1].map(|i| ((r.max[i] - r.min[i]) / 0.5).ceil() as usize);
            for (x, y) in (0..=n[0]).flat_map(|x| (0..=n[1]).map(move |y| (x, y))) {
                let at = [(0, x), (1, y)]
                    .map(|(i, s)| r.min[i] + (r.max[i] - r.min[i]) * s as f32 / n[i] as f32);
                let over = |(_, [a, b]): &&(f32, [[f32; 3]; 2])| {
                    (0..2).all(|i| a[i] <= at[i] && at[i] <= b[i])
                };
                let open = |r: Rect| (0..2).all(|i| r.min[i] < at[i] && at[i] < r.max[i]);
                let shut = blinds.iter().any(|b| over(&b));
                assert!(shut || hole.is_some_and(open), "{name} {level} {at:?}");
            }
            for &(k, [a, b]) in &blinds {
                // A box along each long side.
                let i = usize::from(b[0] - a[0] > b[1] - a[1]);
                for side in 0..2 {
                    let (mut p, mut q) = (a, b);
                    if side == 0 {
                        q[i] = a[i] + 0.06 * k;
                    } else {
                        p[i] = b[i] - 0.06 * k;
                    }
                    let cut = |[c, d]: [[f32; 3]; 2]| {
                        (0..3).all(|i| p[i] + TOUCH < d[i] && c[i] + TOUCH < q[i])
                    };
                    for e in h
                        .shell
                        .pieces
                        .iter()
                        .filter(|e| facade::bounds(e).is_none())
                    {
                        let Some([mut c, mut d]) = rooms::bounds(e) else {
                            continue;
                        };
                        // Only the rod of a chandelier reaches the ceiling.
                        if d[2] - c[2] > 0.6 && c[2] > base + 1.5 {
                            for i in 0..2 {
                                let mid = (c[i] + d[i]) * 0.5;
                                (c[i], d[i]) = (mid - 0.1, mid + 0.1);
                            }
                        }
                        if cut([c, d]) {
                            println!(
                                "{name} {level}: {:x} {c:.3?} {d:.3?} {p:.3?} {q:.3?}",
                                e.model
                            );
                            met += 1;
                        }
                    }
                }
            }
        }
    }
    println!("floors, blinds and the most: {hung:?} in {houses} houses, {met} meet something");
    assert!(houses >= 40, "{houses}");
    // A blind as long as the largest floor here, 27.6 m between its glass, is
    // 13.4 m wide, so two cover its 17.6 m. Where a box would hang before a
    // door or in a lamp it takes more. That may not become the rule, because
    // each blind is an object.
    let [[floors, all, most], [cut, around, widest]] = hung;
    assert!(most <= 6 && all * 2 <= floors * 5, "{hung:?}");
    // An opening parts a ceiling into the stretches before, behind and on both
    // sides of it. That takes 3.5 to 5.5 blinds more for a flight (`ascent`),
    // so 2.5 + 5.5 on average and 6 + 5.5 at most.
    assert!(cut > 10 && widest <= 11 && around <= cut * 8, "{hung:?}");
    assert_eq!(met, 0);
}

/// No sheet stands in a doorway, and how often a house needs one of the small
/// models because no large sheet fits an opening.
#[test]
fn large_panes_leave_the_doors_open_and_the_small_ones_are_the_exception() {
    let (mut houses, mut mixed, mut all, mut small) = (0, 0, 0, 0);
    let drawn = drawings().into_iter().map(|d| d.plans);
    for (i, plans) in drawn.chain([control()]).enumerate() {
        let Ok(h) = resolve(&plans, Choices::default(), Site::SURVEY, leaving(225)) else {
            continue;
        };
        let glass: Vec<_> = h
            .shell
            .pieces
            .iter()
            .filter(|p| p.role == Role::Glass)
            .filter_map(|p| Some((p.model, facade::bounds(p)?.1)))
            .collect();
        for (l, plan) in h.plans.iter().enumerate() {
            let base = l as f32 * WALL_HEIGHT;
            for d in &plan.doors {
                let n = 1 - usize::from(d.span.axis == Axis::Y);
                let shut = glass.iter().find(|(_, [lo, hi])| {
                    lo[n] < d.span.at
                        && d.span.at < hi[n]
                        && lo[1 - n] < d.span.high - 0.01
                        && d.span.low + 0.01 < hi[1 - n]
                        && lo[2] < base + 3.4
                        && base < hi[2]
                });
                assert!(shut.is_none(), "{i}: {:?} behind {shut:?}", d.span);
            }
        }
        let large = mm3(sheet::Pane::ALL[0].model());
        // The sheets beside the stairs are no windows.
        let windows = || glass.iter().filter(|g| sheet::Pane::of(g.0).is_some());
        let few = windows().filter(|g| g.0 != large).count();
        houses += 1;
        mixed += usize::from(few > 0);
        all += windows().count();
        small += few;
    }
    println!("{mixed} of {houses} houses need small panes, {small} of {all} panes");
    assert!(small * 5 < all, "{small} of {all} panes");
}

#[test]
fn every_choice_for_the_outside_gives_a_finished_house() {
    use super::choice::{Exterior, Side, Style, Windows};
    let share = |plans: &[Plan], exterior: Exterior| {
        // `ascent` has these choices with stairs.
        let choices = Choices {
            exterior,
            flat: true,
            ..Choices::default()
        };
        let caps = leaving(MAX_CLOSED as i32);
        let h = resolve(plans, choices, Site::SURVEY, caps)?;
        let mut glass = h.sound.unwrap().glass;
        if h.stand.mirrored {
            glass.iter_mut().for_each(|g| g.swap(2, 3));
        }
        Ok::<_, String>((h.shell.pieces, glass))
    };
    let mut seen = 0;
    for d in drawings().into_iter().step_by(4) {
        let seed = d.seed;
        let Ok((auto, usual)) = share(&d.plans, Exterior::default()) else {
            continue;
        };
        seen += 1;
        for style in Style::ALL {
            let (pieces, glass) = share(&d.plans, Exterior::styled(style))
                .unwrap_or_else(|e| panic!("seed {seed} {style:?}: {e}"));
            for (a, b) in glass.iter().flatten().zip(usual.iter().flatten()) {
                // White piers are 0.9 m broader than those of brown boards.
                assert!((a - b).abs() < 0.16, "seed {seed} {style:?}: {a} {b}");
            }
            assert_eq!(pieces == auto, style == Style::default(), "seed {seed}");
        }
        for level in 0..d.plans.len() {
            for side in Side::ALL {
                let with = |to| {
                    let mut e = Exterior::default();
                    e.set_windows(level, side, to);
                    share(&d.plans, e)
                        .unwrap_or_else(|e| panic!("seed {seed} {side:?}: {e}"))
                        .1
                };
                let [none, some, most] = [Windows::None, Windows::Some, Windows::Most].map(with);
                let i = side as usize;
                assert_eq!(none[level][i], 0., "seed {seed} {side:?}");
                assert!(
                    some[level][i] <= usual[level][i] + 0.001,
                    "seed {seed} {side:?}"
                );
                assert!(
                    most[level][i] >= usual[level][i] - 0.001,
                    "seed {seed} {side:?}"
                );
                // The other walls keep their windows, up to a corner pier.
                for (l, floor) in none.iter().enumerate() {
                    for j in (0..4).filter(|j| (l, *j) != (level, i)) {
                        assert!(
                            (floor[j] - usual[l][j]).abs() < 0.20,
                            "seed {seed} {side:?} {j}"
                        );
                    }
                }
            }
        }
    }
    assert!(seen > 8, "{seen}");
}

#[test]
fn a_house_reaches_the_ground_at_any_height() {
    // No house goes up without a place for its stairs.
    let climbed = |d: &Drawing| super::way::refused(&d.plans, Default::default()).is_none();
    let all = drawings().into_iter().step_by(6);
    for d in all.filter(climbed) {
        for drop in [0.12, 0.35, 0.9, 1.6, 3., 6., 12.] {
            let site = Site {
                street_z: Site::SURVEY.floor[2] - drop,
                ..Site::SURVEY
            };
            let caps = leaving(MAX_CLOSED as i32);
            let h = match resolve(&d.plans, Default::default(), site, caps) {
                Ok(h) => h,
                Err(e) => {
                    assert!(
                        e.starts_with("Move the doorway"),
                        "seed {} {drop}: {e}",
                        d.seed
                    );
                    continue;
                }
            };
            let [closed, all] = h.sound.unwrap().grounded;
            assert!(all > 50 && closed == all, "seed {} {drop}", d.seed);
        }
    }
}

/// Where a survey ray first meets something which stops the player, as a
/// share of its length. Works on boxes, so a sloped piece is left out. The
/// steel stairs have one for every part.
fn met(h: &House, [from, to]: [[f32; 3]; 2]) -> Option<f32> {
    let solid = h.shell.pieces.iter().filter(|p| explicit(p).collision);
    let boxes = solid.flat_map(|p| {
        if let Some(parts) = ship::parts(p.model) {
            let around = |part: [[f32; 3]; 2]| {
                let ends = part.map(|c| site::turned(c.map(|v| v * p.scale), &explicit(p)));
                let at = |i: usize, v: f32| v + p.at[i] - ORIGIN[i];
                [f32::min, f32::max]
                    .map(|f| std::array::from_fn(|i| at(i, f(ends[0][i], ends[1][i]))))
            };
            return parts.into_iter().map(around).collect();
        }
        let shell = facade::bounds(p).map(|b| sheet::solid(p.model, b.1));
        let whole: Option<[[f32; 3]; 2]> = shell.or_else(|| rooms::bounds(p));
        Vec::from_iter(whole)
    });
    boxes
        .filter_map(|[a, b]| {
            let (mut near, mut far) = (0f32, 1f32);
            for i in 0..3 {
                let [p, q] = [from[i] - ORIGIN[i], to[i] - ORIGIN[i]];
                if (q - p).abs() < 1e-6 {
                    if p < a[i] || p > b[i] {
                        return None;
                    }
                    continue;
                }
                let ends = [(a[i] - p) / (q - p), (b[i] - p) / (q - p)];
                near = near.max(ends[0].min(ends[1]));
                far = far.min(ends[0].max(ends[1]));
            }
            (near <= far).then_some(near)
        })
        .reduce(f32::min)
}

#[test]
fn every_survey_ray_meets_the_piece_it_is_meant_for() {
    let (mut walls, mut looked) = (0, [0; 2]);
    let caps = leaving(MAX_CLOSED as i32);
    let houses = drawings().into_iter().flat_map(|d| {
        // With the furniture of the surveys, and with a style.
        let two = [Choices::surveyed(), Choices::default()];
        two.map(|c| (d.seed, resolve(&d.plans, c, Site::SURVEY, caps)))
    });
    for (seed, h) in houses {
        let Ok(h) = h else {
            continue;
        };
        for p in &h.shell.probes {
            let ray = p.ray();
            let what = format!("seed {seed} {:?} {:?} {:?}", p.check, p.at, p.across);
            let at = met(&h, ray).unwrap_or_else(|| panic!("{what} meets nothing"));
            let long = (0..3)
                .map(|i| (ray[1][i] - ray[0][i]).powi(2))
                .sum::<f32>()
                .sqrt();
            if let Some((_, face)) = p.across {
                walls += 1;
                // The ray starts 0.22 m in front of the face it looks for.
                assert!(
                    (at * long - 0.22).abs() < 0.02,
                    "{what} at {:.3}",
                    at * long
                );
                assert!(face != 0., "{what}");
            } else {
                let base = p.level as f32 * WALL_HEIGHT;
                let z = ray[0][2] - ORIGIN[2] - base - at * long;
                // The dark floor of a room lies on that of the house. No leaf of
                // a room is solid (`paint`), so the ray goes through it.
                let grey = mm3(super::sheet::Stone::Grey.broad());
                let dark = h.shell.pieces.iter().filter(|q| q.model == grey);
                let dark = dark.filter_map(|q| {
                    let [a, b] = facade::bounds(q)?.1;
                    let here = (0..2).all(|i| a[i] <= p.at[i] && p.at[i] <= b[i]);
                    let lies = (0.02..0.1).contains(&(b[2] - base)) && a[2] < base;
                    let q = explicit(q);
                    assert!(!(here && lies && q.collision), "{what} on a solid leaf");
                    (here && lies).then_some(sheet::drawn(&q)?[1] - base)
                });
                let seen = dark.reduce(f32::max);
                // It meets the white sheet a little under the marble at 18 mm,
                // which is less than 2 cm under the dark stone one sees.
                assert!((0.003..0.019).contains(&z), "{what} at {z:.3}");
                if let Some(seen) = seen {
                    let under = seen - z;
                    assert!(
                        (0. ..kerb::SINK).contains(&under),
                        "{what} {under:.3} under"
                    );
                }
                looked[usize::from(seen.is_some())] += 1;
            }
        }
    }
    assert!(
        walls > 500 && looked[0] > 500 && looked[1] > 0,
        "{walls} {looked:?}"
    );
}

#[test]
fn every_pane_is_tried_from_both_sides_and_at_both_ends() {
    let (mut panes, mut ends) = (0, [0; 2]);
    for d in drawings() {
        let Ok(h) = raised(&d.plans, leaving(MAX_CLOSED as i32)) else {
            continue;
        };
        for p in h.shell.pieces.iter().filter(|p| p.collision) {
            let kind = sheet::Pane::of(p.model);
            // The others are dirty in front of a bright sky.
            assert!(!matches!(
                kind,
                Some(sheet::Pane::Clear | sheet::Pane::Long)
            ));
            if kind.is_none() || p.role != Role::Glass {
                continue;
            }
            panes += 1;
            let [lo, hi] = sheet::solid(p.model, facade::bounds(p).unwrap().1);
            let n = usize::from(hi[1] - lo[1] < hi[0] - lo[0]);
            let at = (lo[n] + hi[n]) * 0.5;
            let mine = |s: &&super::Sample| {
                let up = s.level as f32 * WALL_HEIGHT + 1.4;
                s.across.is_some_and(|a| a.0 == n)
                    && (s.at[n] - at).abs() < 0.001
                    && (lo[1 - n]..=hi[1 - n]).contains(&s.at[1 - n])
                    && (lo[2]..=hi[2]).contains(&up)
            };
            let rays: Vec<_> = h.shell.probes.iter().filter(mine).collect();
            let what = format!("seed {} {lo:.2?} {hi:.2?}", d.seed);
            for sign in [-1., 1.] {
                let side = rays.iter().filter(|s| s.across.unwrap().1 * sign > 0.);
                let x: Vec<_> = side.map(|s| s.at[1 - n]).collect();
                assert!(!x.is_empty(), "{what} not from side {sign}");
                let near = |end: f32| x.iter().any(|x| (x - end).abs() < 0.04);
                ends[0] += usize::from(near(lo[1 - n])) + usize::from(near(hi[1 - n]));
                ends[1] += 2;
            }
        }
    }
    // Before the others stands stone which stops the player as well.
    assert!(ends[0] * 10 > ends[1] * 8, "{ends:?}");
    assert!(panes > 500, "{panes}");
}

/// Decks in front of the faces of the boards hid half of a ceiling in HomeScout
/// 20261222-041906-643. The plaster is flat, so its box ends at its face.
#[test]
fn no_floor_comes_through_the_ceiling_below_it() {
    let mut over = 0;
    let caps = leaving(MAX_CLOSED as i32);
    for d in drawings() {
        // Without stairs. A floor with an opening has no decks.
        let Ok(h) = resolve(&d.plans, Choices::surveyed(), Site::SURVEY, caps) else {
            continue;
        };
        let flat = h.shell.pieces.iter();
        let flat: Vec<_> = flat
            .filter_map(|p| Some((p, facade::bounds(p)?.1)))
            .filter(|(_, [a, b])| b[2] - a[2] < 0.6)
            .collect();
        // The white sheets which look up carry a floor, those which look down
        // are ceilings.
        let sheets = |up: bool| {
            let white = flat.iter().filter(|(p, _)| p.model == mm3(sheet::PLASTER));
            white.filter(move |(p, _)| {
                (site::turned(sheet::Stone::Plaster.normal(), p)[2] > 0.) == up
            })
        };
        for (_, [lo, hi]) in sheets(false) {
            for (_, [a, b]) in sheets(true) {
                let meets = (0..2).all(|i| lo[i] < b[i] && a[i] < hi[i]);
                if meets && b[2] > hi[2] && a[2] < hi[2] + 1. {
                    over += 1;
                    assert!(
                        a[2] > lo[2] + 0.002,
                        "seed {} floor {} face {}",
                        d.seed,
                        a[2],
                        lo[2]
                    );
                }
            }
        }
    }
    assert!(over > 100, "{over}");
}

#[test]
fn nobody_walks_through_a_wall() {
    let mut points = 0;
    for d in drawings() {
        let Ok(h) = raised(&d.plans, leaving(MAX_CLOSED as i32)) else {
            continue;
        };
        let pieces = h.shell.pieces.iter().filter(|p| explicit(p).collision);
        let solid: Vec<_> = pieces.filter_map(|p| Some(facade::bounds(p)?.1)).collect();
        for (level, plan) in h.plans.iter().enumerate() {
            let base = level as f32 * WALL_HEIGHT;
            for w in &plan.walls {
                let i = usize::from(w.axis == Axis::Y);
                // The marble of a stub beside a door is too narrow to pass, and
                // between two vehicles stands a thin post.
                if w.high - w.low < 0.55 {
                    continue;
                }
                let steps = ((w.high - w.low - 0.2) / 0.1) as usize;
                for (step, up) in (0..=steps).flat_map(|n| [0.4, 1.0, 1.7].map(|z| (n, z))) {
                    let x = w.low + 0.1 + step as f32 * 0.1;
                    let z = base + up;
                    let shut = solid.iter().any(|[a, b]| {
                        a[i] < x + 0.16
                            && x - 0.16 < b[i]
                            && a[2] < z
                            && z < b[2]
                            && a[1 - i] < w.at + 0.3
                            && w.at - 0.3 < b[1 - i]
                    });
                    points += 1;
                    assert!(shut, "seed {} floor {level} at {x} {w:?}", d.seed);
                }
            }
        }
    }
    assert!(points > 10_000, "{points}");
}

#[test]
fn no_tank_looks_out_through_the_door_of_its_room() {
    let mut tanks = 0;
    let caps = leaving(MAX_CLOSED as i32);
    for d in drawings() {
        // Without stairs, which take the objects of some tanks.
        let Ok(h) = resolve(&d.plans, Choices::surveyed(), Site::SURVEY, caps) else {
            continue;
        };
        for &(level, i, _) in &h.shell.tanks {
            let plan = &h.plans[level];
            let room = &plan.rooms[i];
            let (axis, sign) = room.inward(plan).unwrap();
            let id = Entrance::Room(room.id);
            let door = plan.doors.iter().find(|d| d.entrance == id).unwrap();
            let line = if sign > 0. {
                plan.house.min[axis]
            } else {
                plan.house.max[axis]
            };
            let x = door.span.center()[1 - axis];
            let between = plan.rooms.iter().any(|r| {
                r.floor.min[1 - axis] < x
                    && x < r.floor.max[1 - axis]
                    && (r.floor.center()[axis] - door.span.at) * sign < 0.
            });
            let way_out = plan.doors.iter().any(|d| {
                d.span.at == line
                    && usize::from(d.span.axis == Axis::X) == axis
                    && d.span.low - 1. < x
                    && x < d.span.high + 1.
            });
            if between || way_out {
                continue;
            }
            tanks += 1;
            let base = level as f32 * WALL_HEIGHT + 1.5;
            let stone: Vec<_> = h
                .shell
                .pieces
                .iter()
                .filter(|p| p.role == Role::Finish)
                .filter_map(|p| facade::bounds(p).map(|b| b.1))
                .filter(|[a, b]| (a[axis] - line).abs() < 0.3 && a[2] < base && base < b[2])
                .collect();
            for step in -8..=8 {
                let x = x + step as f32 * 0.1;
                let shut = stone
                    .iter()
                    .any(|[a, b]| a[1 - axis] < x && x < b[1 - axis]);
                assert!(shut, "seed {} floor {level} at {x}", d.seed);
            }
        }
    }
    assert!(tanks > 5, "{tanks}");
}

/// Beside a doorway the end of a wall can be seen. Nothing in it may be hollow
/// from one face of the wall to the other, and a slab with a raw back half may
/// not end there.
#[test]
fn every_wall_ends_closed_beside_a_door() {
    let mut ends = 0;
    for d in drawings() {
        let Ok(h) = raised(&d.plans, leaving(MAX_CLOSED as i32)) else {
            continue;
        };
        let shell = h.shell.pieces.iter().filter(|p| sheet::stops(p.model));
        let all: Vec<_> = shell
            .filter_map(|p| Some((p.model, facade::bounds(p)?.1)))
            .collect();
        for (level, plan) in h.plans.iter().enumerate() {
            let z = level as f32 * WALL_HEIGHT + 1.5;
            // Between two vehicles stands a post, which has no end.
            let vehicle = |d: &&Door| matches!(d.entrance, Entrance::Vehicle(_));
            for door in plan.doors.iter().filter(|d| !vehicle(d)) {
                let s = door.span;
                let i = usize::from(s.axis == Axis::Y);
                for (x, side) in [(s.low, -1.), (s.high, 1.)] {
                    // What stands upright within a hand's breadth of the edge.
                    let near: Vec<_> = all
                        .iter()
                        .filter(|(_, [a, b])| {
                            let edge = if side > 0. { a[i] } else { b[i] };
                            (edge - x).abs() < 0.08
                                && b[1 - i] > s.at - 0.2
                                && a[1 - i] < s.at + 0.2
                                && (a[2]..b[2]).contains(&z)
                        })
                        .collect();
                    let why =
                        || format!("seed {} level {level} {:?} at {x}", d.seed, door.entrance);
                    assert!(!near.is_empty(), "{}: nothing beside it", why());
                    assert!(near.iter().all(|p| p.0 != mm3(jamb::MODEL)), "{}", why());
                    let lo = near.iter().map(|p| p.1[0][1 - i]).fold(9e9, f32::min);
                    let hi = near.iter().map(|p| p.1[1][1 - i]).fold(-9e9, f32::max);
                    let mut deep = lo + 0.005;
                    while deep < hi {
                        let closed = near
                            .iter()
                            .any(|p| p.1[0][1 - i] <= deep && deep <= p.1[1][1 - i]);
                        assert!(closed, "{}: hollow at {deep}", why());
                        deep += 0.01;
                    }
                    ends += 1;
                }
            }
        }
    }
    assert!(ends > 200, "{ends}");
}

/// The leaves of the front door leave the way in free, and nothing stands in
/// them.
#[test]
fn the_front_door_stands_open_and_clear() {
    let mut seen = [0; 3];
    for d in drawings() {
        let Ok(h) = raised(&d.plans, leaving(MAX_CLOSED as i32)) else {
            continue;
        };
        let front = |d: &&Door| matches!(d.entrance, Entrance::Front(_));
        let door = h.plans[0].doors.iter().find(front).unwrap().span;
        let (leaves, rest): (Vec<_>, Vec<_>) = h
            .shell
            .pieces
            .iter()
            .partition(|p| p.model == mm3(sheet::DOOR));
        seen[leaves.len()] += 1;
        let mut free = [door.low, door.high];
        for p in leaves {
            let (_, [a, b]) = facade::bounds(p).unwrap();
            assert!(a[0] > door.low && b[0] < door.high, "seed {}", d.seed);
            assert!(a[2] > 0.03 && b[2] < 3.5, "seed {}", d.seed);
            if a[0] - door.low < door.high - b[0] {
                free[0] = b[0];
            } else {
                free[1] = a[0];
            }
            for q in &rest {
                let [c, e] = match facade::bounds(q) {
                    Some(b) => b.1,
                    None => rooms::bounds(&explicit(q)).unwrap_or([[9e9; 3]; 2]),
                };
                let meet = (0..3).all(|i| a[i] < e[i] - 0.002 && c[i] < b[i] - 0.002);
                assert!(!meet, "seed {}: {:x} in the front door", d.seed, q.model);
            }
        }
        assert!(free[1] - free[0] > 1.29, "seed {}: {free:?}", d.seed);
    }
    assert!(seen[0] == 0 && seen[1] > 3 && seen[2] > 3, "{seen:?}");
}

/// The white sheet which hides the rough edge of a stone floor or roof lies
/// under all of it, or it would show through the stone.
#[test]
fn the_stone_of_a_floor_looks_out_of_its_white_edge() {
    let mut over = 0;
    for d in drawings() {
        let Ok(h) = raised(&d.plans, leaving(MAX_CLOSED as i32)) else {
            continue;
        };
        let flat = h.shell.pieces.iter();
        let flat: Vec<_> = flat
            .filter_map(|p| Some((p, facade::bounds(p)?.1)))
            .filter(|(_, [a, b])| b[2] - a[2] < 0.6)
            .collect();
        let white = |p: &Extra| p.model == mm3(sheet::PLASTER);
        let stone = |p: &Extra| [sheet::GREY, sheet::PALE].iter().any(|m| p.model == mm3(m));
        for (p, [a, b]) in flat.iter().filter(|(p, _)| white(p)) {
            for (_, [lo, hi]) in flat.iter().filter(|(p, _)| stone(p)) {
                // The eaves of the house reach 1.1 m over the garage.
                let meets = (0..2).all(|i| lo[i] < b[i] - 1.5 && a[i] + 1.5 < hi[i]);
                let into = lo[2] < b[2] && hi[2] > a[2];
                if meets && into {
                    over += 1;
                    assert!(hi[2] > b[2] + 0.002, "seed {} {} {}", d.seed, hi[2], b[2]);
                    // Nor may it come out of the ceiling below. The sheets
                    // around an opening are thinner than some of the stone and
                    // hang free over that ceiling.
                    let plaster = sheet::Stone::Plaster;
                    let ceiling = site::turned(plaster.normal(), p)[2] < 0.;
                    assert!(
                        !ceiling || lo[2] > a[2] + 0.002,
                        "seed {} {} {}",
                        d.seed,
                        lo[2],
                        a[2]
                    );
                }
            }
        }
    }
    assert!(over > 300, "{over}");
}

/// The frame of an aquarium came out through a thinner roof and left two dark
/// slits in it (HomeScout 20261222-061418-259).
#[test]
fn nothing_comes_out_through_the_roof() {
    let (mut under, mut tanks) = (0, 0);
    let caps = leaving(MAX_CLOSED as i32);
    for d in drawings() {
        // Without stairs, which take the objects of some tanks.
        let Ok(h) = resolve(&d.plans, Choices::surveyed(), Site::SURVEY, caps) else {
            continue;
        };
        let house = h.plans[0].house;
        let over: Vec<_> = h
            .shell
            .pieces
            .iter()
            .filter_map(|p| {
                let b = facade::bounds(p).map(|b| b.1).or_else(|| rooms::bounds(p));
                Some((p, b?))
            })
            .filter(|(_, [a, b])| (0..2).all(|i| a[i] < house.max[i] && b[i] > house.min[i]))
            .collect();
        let top = |p: &[[f32; 3]; 2]| p[1][2];
        let cap = over.iter().map(|(_, b)| top(b)).fold(0., f32::max);
        for (p, b) in &over {
            // The leaves of the roof lie one step behind each other.
            let roof = p.role == Role::Finish && b[1][0] - b[0][0] > 4. && b[1][1] - b[0][1] > 4.;
            if roof && top(b) > cap - 0.02 {
                continue;
            }
            under += 1;
            assert!(
                top(b) < cap - 0.02,
                "seed {} {:x} {}",
                d.seed,
                p.model,
                top(b) - cap
            );
        }
        tanks += h.shell.tanks.len();
    }
    assert!(under > 3_000 && tanks > 5, "{under} {tanks}");
}

/// The edge of a cloth under the floors looked like a rug (HomeScout
/// 20261222-061418-259). What finishes the house is stone, wood, plaster or a
/// panel with a known box.
#[test]
fn no_rug_is_built_into_the_house() {
    let mut finishes = 0;
    for d in drawings() {
        let Ok(h) = raised(&d.plans, leaving(MAX_CLOSED as i32)) else {
            continue;
        };
        for p in h.shell.pieces.iter().filter(|p| p.role != Role::Plain) {
            finishes += 1;
            let known = facade::bounds(p).is_some() || p.tilt == style::ACCENT;
            assert!(known, "seed {} {:x}", d.seed, p.model);
            assert_ne!(p.model, mm3("mint_rug_05b"), "seed {}", d.seed);
        }
    }
    assert!(finishes > 5_000, "{finishes}");
}
