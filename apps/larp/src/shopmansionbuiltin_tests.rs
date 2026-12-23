//! Built-in furniture in the rooms of generated houses, as solids and as the
//! mesh of their floor.
use std::collections::HashMap;
use std::fmt::Write;

use super::super::super::architect;
use super::super::super::onemodel;
use super::super::house::{Caps, Choices, resolve, tests::GAME};
use super::super::interior::Interior;
use super::super::kerb;
use super::super::models::{self, Most};
use super::super::property::drawings;
use super::super::ship;
use super::super::site::Site;
use super::super::{Plan, inspect_tests, mm3, plot, preview};
use super::*;

const ALONE: Caps = Caps {
    models: true,
    alone: true,
    ..GAME
};

/// Kinds of rooms with something built in.
const KINDS: [RoomKind; 12] = [
    RoomKind::Library,
    RoomKind::Kitchen,
    RoomKind::Living,
    RoomKind::Bedroom,
    RoomKind::Bathroom,
    RoomKind::Dressing,
    RoomKind::Bar,
    RoomKind::Cinema,
    RoomKind::Vault,
    RoomKind::Study,
    RoomKind::Dining,
    RoomKind::Gym,
];

fn furnished(plans: &[Plan], choices: Choices) -> House {
    resolve(plans, choices, Site::SURVEY, ALONE).unwrap()
}

/// Every `n`th drawing which can be built, with rooms of these kinds in turn
/// and each style after the other.
fn houses(n: usize) -> impl Iterator<Item = (String, Vec<Plan>, Choices)> {
    let all = drawings().into_iter().step_by(n).enumerate();
    all.filter_map(|(i, d)| {
        let mut plans = d.plans;
        let rooms = plans.iter_mut().flat_map(|p| &mut p.rooms).enumerate();
        for (j, room) in rooms {
            room.spec.kind = KINDS[(i + j) % KINDS.len()];
        }
        let style = Style::ALL[i % Style::ALL.len()];
        let choices = Choices::styled(Some(style), Interior::default());
        resolve(&plans, choices, Site::SURVEY, GAME).ok()?;
        Some((format!("seed {} {style:?}", d.seed), plans, choices))
    })
}

/// The parts of the shell, and what is built in.
fn split(h: &House) -> (&[Solid], &[Solid]) {
    let all = &h.shell.fabric.parts;
    all.split_at(all.len() - h.shell.fabric.built_in)
}

fn ends(s: &Solid) -> Box3 {
    [-1., 1.].map(|k| std::array::from_fn(|i| s.middle[i] + k * s.half[i]))
}

/// Edges of the triangles of a house which are not used as often there as
/// back.
fn open_edges(parts: &[Solid]) -> usize {
    let mut used: HashMap<[[i64; 3]; 2], i32> = HashMap::new();
    for s in &mesh::build(parts, true).unwrap().storeys {
        for (_, m) in &s.meshes {
            for t in m.indices.chunks_exact(3) {
                let p = [0, 1, 2].map(|i| {
                    let at = m.vertices[usize::from(t[i])].at;
                    let at = |i: usize| f64::from(at[i]) + f64::from(s.origin[i]);
                    std::array::from_fn(|i| (at(i) / STEP).round() as i64)
                });
                for i in 0..3 {
                    let (a, b) = (p[i], p[(i + 1) % 3]);
                    *used.entry([a.min(b), a.max(b)]).or_default() += if a < b { 1 } else { -1 };
                }
            }
        }
    }
    used.values().filter(|n| **n != 0).count()
}

#[test]
fn everything_built_in_is_closed_and_opens_no_wall() {
    let mut parts = 0;
    for (name, plans, choices) in houses(4) {
        let h = furnished(&plans, choices);
        let (shell, own) = split(&h);
        let seen: Vec<_> = own.iter().filter(|s| s.drawn).copied().collect();
        assert_eq!(open_edges(&seen), 0, "{name}");
        // The shell has sides which are never drawn.
        assert!(
            open_edges(&h.shell.fabric.parts) <= open_edges(shell),
            "{name}"
        );
        parts += seen.len();
    }
    println!("{parts} parts");
    assert!(parts > 1_000);
}

/// The mesh makes one edge of two which are nearer to each other than 2 mm.
#[test]
fn no_edge_of_the_shell_moves_for_a_built_in() {
    for (name, plans, choices) in houses(5) {
        let h = furnished(&plans, choices);
        let (shell, own) = split(&h);
        let [shell, own] = [shell, own].map(Edges::of);
        for (axis, own) in own.0.iter().enumerate() {
            for v in own {
                let all = &shell.0[axis];
                let i = all.partition_point(|e| e < v);
                let near = all[i.saturating_sub(1)..].iter().take(2);
                let gap = near.map(|e| (e - v).abs()).min().unwrap_or(i32::MAX);
                assert!(gap == 0 || gap >= JOIN, "{name}: {gap} steps at {v}");
            }
            let close = own.windows(2).filter(|w| w[1] - w[0] < JOIN).count();
            assert_eq!(close, 0, "{name}: own edges");
        }
    }
}

/// The survey looks down at every floor from 30 cm over what one sees there, and
/// a box which it starts in does not stop it. What it meets lies less than 2 cm
/// from what one sees: on the stone, on the step of a tub, and over the head of
/// the stairs, whose own box ends higher than the stone on it.
#[test]
fn every_look_at_a_floor_meets_what_one_sees() {
    const FROM: f32 = 0.30;
    let models = ship::MODELS.map(mm3);
    let on = |[a, b]: &Box3, at: [f32; 2]| (0..2).all(|i| a[i] <= at[i] && at[i] <= b[i]);
    let (mut tubs, mut steps, mut heads, mut met, mut worst) = (0, 0, 0, 0, 0f32);
    for (name, mut plans, choices) in houses(2) {
        // Only these have something low to step on.
        let rooms = plans.iter_mut().flat_map(|p| &mut p.rooms);
        rooms.for_each(|r| r.spec.kind = RoomKind::Bathroom);
        let choices = Choices {
            make: shaft::Make::Ship,
            ..choices
        };
        let Ok(mut h) = resolve(&plans, choices, Site::SURVEY, ALONE) else {
            continue;
        };
        let feet = kerb::feet(&h.shell);
        let decks = &h.shell.decks;
        let flights = h.shell.pieces.iter().filter(|p| models.contains(&p.model));
        let flights: Vec<Box3> = flights.filter_map(|p| Some(facade::bounds(p)?.1)).collect();
        // Too far over the stone to have ever given a pair of looks.
        for (d, b) in decks
            .iter()
            .flat_map(|d| flights.iter().map(move |b| (d, b)))
        {
            let over = b[1][2] - d.top;
            assert!(
                over.abs() > 0.03,
                "{name}: a flight ends {over} over a floor"
            );
        }
        let low = |s: &&Solid| s.stops && s.half[2] < 0.1;
        tubs += h.shell.fabric.furniture().iter().filter(low).count();
        let boxes = mesh::build(&h.shell.fabric.parts, true).unwrap().storeys;
        let boxes = boxes.iter().flat_map(|s| {
            s.obstacles.iter().map(|o| {
                [-1., 1.]
                    .map(|k| std::array::from_fn(|i| s.origin[i] + o.middle[i] + k * o.half[i]))
            })
        });
        let boxes: Vec<Box3> = boxes.collect();
        for (i, d) in decks.iter().enumerate() {
            let mine = || feet.iter().filter(|f| f.deck == i);
            let pairs = 2 * mine().filter(|f| f.across).count();
            let least = kerb::grid(d.seen, 4).len() + pairs;
            assert!(mine().count() >= least, "{name}: fewer than {least} looks");
        }
        for f in feet.iter().filter(|f| !f.tight) {
            assert!(!models.contains(&f.stone), "{name}: {f:?}");
            let deck = decks[f.deck].top;
            if flights
                .iter()
                .any(|b| on(b, f.at) && (b[1][2] - deck).abs() < 0.05)
            {
                assert!(f.top < deck + 0.02, "{name}: {f:?}");
                heads += 1;
            }
            steps += usize::from(f.stone == kerb::BUILT_IN);
            let under = boxes.iter().filter(|b| on(b, f.at)).map(|b| b[1][2]);
            let top = under
                .filter(|z| *z < f.top + FROM)
                .fold(f32::NEG_INFINITY, f32::max);
            let over = top - f.top;
            // The survey counts these as looks which met no floor.
            if over.abs() < 0.15 {
                assert!(over.abs() < kerb::SINK, "{name}: {over:+.3} at {f:?}");
                worst = worst.max(over.abs());
                met += 1;
            }
        }
        // A look stays where it is without the built-ins.
        h.shell.fabric.take_furniture();
        let bare = kerb::feet(&h.shell);
        let places = |all: &[kerb::Foot]| all.iter().map(|f| f.at).collect::<Vec<_>>();
        assert_eq!(places(&bare), places(&feet), "{name}");
        assert!(bare.iter().all(|f| f.stone != kerb::BUILT_IN), "{name}");
    }
    println!(
        "{met} looks met a floor, {steps} on {tubs} built-ins, {heads} over stairs, {worst:.3} m"
    );
    assert!(steps > 0 && tubs > 0 && heads > 10 && met > 1_000);
}

/// Doorways with the way through them, stairs, windows and furniture.
#[test]
fn nothing_is_built_into_a_way_a_window_or_the_furniture() {
    let mut seen = 0;
    for (name, plans, choices) in houses(3) {
        let h = furnished(&plans, choices);
        let bare = Bare::of(&h.shell.pieces, vec![0.; plans.len()]);
        for s in split(&h).1 {
            seen += 1;
            let base = s.floor as f32 * WALL_HEIGHT;
            let at = ends(s);
            let in_way = |r: &Rect, by: f32| {
                (0..2).all(|i| at[0][i] < r.max[i] + by && at[1][i] > r.min[i] - by)
            };
            assert!(at[0][2] > base - 0.001 && at[1][2] < base + WALL_HEIGHT);
            // The beams under the ceiling go over the ways.
            let over = at[0][2] > base + HEAD;
            for d in h.plans[s.floor].doors.iter().filter(|_| !over) {
                assert!(!in_way(&reef::approach(d), -0.003), "{name}: {d:?} {at:?}");
            }
            for (_, r) in bare.panes.iter().filter(|p| p.0 == s.floor) {
                // As deep as a curtain is, and as long as the glass.
                let thin = usize::from(r.max[1] - r.min[1] < r.max[0] - r.min[0]);
                let by = |i: usize| if i == thin { 0.35 } else { 0. };
                let before =
                    (0..2).all(|i| at[0][i] < r.max[i] + by(i) && at[1][i] > r.min[i] - by(i));
                assert!(!before, "{name}: glass {r:?} {at:?}");
            }
            for (_, r) in shaft::taken(&h.shell.climb.shafts, plans.len())
                .iter()
                .filter(|p| p.0 == s.floor)
            {
                // What nobody bumps into may go behind them, on the wall.
                let by = if s.stops { 0.2 } else { 0. };
                assert!(!in_way(r, by), "{name}: stairs {r:?} {at:?}");
            }
            for p in h.shell.furnishings.iter().flatten() {
                let Some(b) = rooms::bounds(&p.prop) else {
                    continue;
                };
                let meets = (0..3).all(|i| b[0][i] < at[1][i] - 0.01 && at[0][i] + 0.01 < b[1][i]);
                assert!(!meets, "{name}: {} {b:?} {at:?}", p.name);
            }
        }
    }
    println!("{seen} parts");
    assert!(seen > 1_000);
}

/// A step of the grid on which a visitor walks.
const CELL: f32 = 0.1;
/// Half the width of the way between built-ins and furniture.
const HALF: f32 = 0.4;

/// How many of these places one can walk to from the first of them, between
/// these boxes.
fn doors_reached(room: Rect, doors: &[[f32; 2]], solid: &[Rect]) -> usize {
    let size: [usize; 2] =
        std::array::from_fn(|i| ((room.max[i] - room.min[i]) / CELL) as usize + 1);
    let at = |n: [usize; 2]| std::array::from_fn(|i| room.min[i] + n[i] as f32 * CELL);
    let free = |p: [f32; 2]| {
        solid.iter().all(|r| {
            let d: [f32; 2] = std::array::from_fn(|i| (r.min[i] - p[i]).max(p[i] - r.max[i]));
            d[0].max(0.).hypot(d[1].max(0.)) >= HALF
        })
    };
    let cell = |p: [f32; 2]| -> [usize; 2] {
        std::array::from_fn(|i| (((p[i] - room.min[i]) / CELL).round() as usize).min(size[i] - 1))
    };
    let Some(first) = doors.first() else { return 0 };
    let mut met = vec![false; size[0] * size[1]];
    let mut next = vec![cell(*first)];
    while let Some(n) = next.pop() {
        let i = n[1] * size[0] + n[0];
        if met[i] || !free(at(n)) {
            continue;
        }
        met[i] = true;
        for i in 0..2 {
            for by in [-1, 1] {
                let mut to = n;
                match n[i].checked_add_signed(by) {
                    Some(v) if v < size[i] => to[i] = v,
                    _ => continue,
                }
                next.push(to);
            }
        }
    }
    let reached = |p: &&[f32; 2]| {
        let [x, y] = cell(**p);
        met[y * size[0] + x]
    };
    doors.iter().filter(reached).count()
}

#[test]
fn every_door_of_a_floor_is_reached_as_without_built_ins() {
    let mut seen = 0;
    for (name, plans, choices) in houses(2) {
        let h = furnished(&plans, choices);
        let furniture: Vec<_> = super::super::interior::solid(&h.shell)
            .into_iter()
            .filter(|(level, [a, _])| a[2] < *level as f32 * WALL_HEIGHT + 1.8)
            .map(|(level, [a, b])| (level, Rect::between([a[0], a[1]], [b[0], b[1]])))
            .collect();
        for (level, plan) in h.plans.iter().enumerate() {
            let own = split(&h).1.iter().filter(|s| s.stops && s.floor == level);
            let own: Vec<_> = own
                .map(|s| {
                    let [a, b] = ends(s);
                    Rect::between([a[0], a[1]], [b[0], b[1]])
                })
                .collect();
            // The walls without their doors.
            let mut solid = Vec::new();
            for w in &plan.walls {
                let doors = plan.doors.iter().map(|d| d.span);
                let doors = doors.filter(|s| s.axis == w.axis && (s.at - w.at).abs() < 0.01);
                let doors: Vec<_> = doors.map(|s| [s.low, s.high]).collect();
                for [a, b] in envelope::without([w.low, w.high], &doors) {
                    let along = [[a, w.at - 0.1], [b, w.at + 0.1]];
                    let [a, b] = match w.axis {
                        Axis::X => along,
                        Axis::Y => along.map(|[x, y]| [y, x]),
                    };
                    solid.push(Rect::between(a, b));
                }
            }
            solid.extend(furniture.iter().filter(|f| f.0 == level).map(|f| f.1));
            // A step before and behind each door.
            let doors: Vec<_> = plan
                .doors
                .iter()
                .flat_map(|d| {
                    let n = usize::from(d.span.axis == Axis::X);
                    [-0.7, 0.7].map(|by| {
                        let mut p = d.span.center();
                        p[n] += by;
                        p
                    })
                })
                .filter(|p| (0..2).all(|i| plan.house.min[i] < p[i] && p[i] < plan.house.max[i]))
                .collect();
            let before = doors_reached(plan.house, &doors, &solid);
            solid.extend(&own);
            let after = doors_reached(plan.house, &doors, &solid);
            assert!(
                after >= before,
                "{name}: level {level}: {after} of {before}"
            );
            seen += after;
        }
    }
    println!("{seen} doors");
    assert!(seen > 100, "{seen} doors");
}

#[test]
fn a_floor_stops_the_player_with_few_boxes() {
    let mut kinds: HashMap<String, [usize; 2]> = HashMap::new();
    for (name, plans, choices) in houses(4) {
        let h = furnished(&plans, choices);
        let (shell, own) = split(&h);
        let [all, bare] = [&h.shell.fabric.parts, shell].map(|p| mesh::build(p, true).unwrap());
        for (s, b) in all.storeys.iter().zip(&bare.storeys) {
            let [n, before] = [s, b].map(|s| s.obstacles.len());
            let corners =
                |s: &mesh::Storey| s.meshes.iter().map(|m| m.1.vertices.len()).sum::<usize>();
            println!(
                "{name} floor {}: boxes {before} -> {n}, corners {} -> {}",
                s.floor,
                corners(b),
                corners(s)
            );
            assert!(
                n <= BOXES.max(before),
                "{name}: {n} boxes on floor {}",
                s.floor
            );
            assert!(corners(s) < 60_000, "{name}: {} corners", corners(s));
            onemodel::packed(s).unwrap();
        }
        for (level, plan) in h.plans.iter().enumerate() {
            for room in &plan.rooms {
                let r = room.floor;
                let mine = own.iter().any(|s| {
                    s.stops
                        && s.floor == level
                        && (0..2).all(|i| r.min[i] < s.middle[i] && s.middle[i] < r.max[i])
                });
                let n = kinds.entry(format!("{:?}", room.spec.kind)).or_default();
                n[usize::from(mine)] += 1;
            }
        }
    }
    println!("without and with something large built in: {kinds:?}");
    // Some rooms have no wall which is long enough between doors and glass.
    let [without, with] = [0, 1].map(|i| kinds.values().map(|n| n[i]).sum::<usize>());
    assert!(with > without, "{kinds:?}");
}

#[test]
fn the_same_house_gets_the_same_and_only_one_of_models() {
    let mut seen = 0;
    for (name, plans, choices) in houses(12) {
        let [a, b] = [(); 2].map(|()| furnished(&plans, choices));
        assert_eq!(a.shell.fabric.parts, b.shell.fabric.parts, "{name}");
        seen += a.shell.fabric.built_in;
        for models in [false, true] {
            let h = resolve(&plans, choices, Site::SURVEY, Caps { models, ..GAME }).unwrap();
            let some = h.shell.fabric.built_in > 0;
            assert_eq!(some, models && EVERY_HOUSE, "{name}");
        }
    }
    assert!(seen > 0);
}

fn corners_of(s: &mesh::Storey) -> usize {
    s.meshes.iter().map(|m| m.1.vertices.len()).sum()
}

/// Refuses a floor with more corners than this. Every part has corners, but a
/// panel on a wall has no box.
struct Picky(Vec<usize>);

impl models::Title for Picky {
    fn ready(&self) -> Result<bool, models::Fail> {
        Ok(true)
    }

    fn write(&self, floor: &mesh::Storey) -> Result<u64, models::Fail> {
        let most = self.0[floor.floor];
        let corners = corners_of(floor);
        if corners > most {
            return Err(models::Fail::Always(format!("more than {most} corners")));
        }
        Ok(corners as u64)
    }

    fn room(&self, _: &[u64]) -> Result<(), models::Fail> {
        Ok(())
    }

    fn known(&self, _: u64) -> Result<bool, models::Fail> {
        Ok(true)
    }
}

/// Whatever is wrong with the built-ins, the floors are written without them.
#[test]
fn a_fault_of_the_built_ins_costs_the_house_only_these() {
    for (name, plans, choices) in houses(20) {
        let mut h = furnished(&plans, choices);
        // As it is written, so mirrored if the garage is on the left.
        let parts = h.parts().0;
        let bare = &parts[..parts.len() - h.shell.fabric.built_in];
        let bare = mesh::build(bare, true).unwrap().storeys;
        let corners = bare.iter().map(|s| corners_of(s) as u64);
        let corners: Vec<_> = corners.collect();
        let written = |h: &House, most: Vec<usize>| {
            let all = models::write(h, &Picky(most), false).unwrap();
            all.iter().map(|f| f.piece.model).collect::<Vec<_>>()
        };
        let any = vec![usize::MAX; bare.len()];
        assert_ne!(written(&h, any.clone()), corners, "{name}");
        let few = bare.iter().map(corners_of).collect();
        assert_eq!(written(&h, few), corners, "{name}");
        // One which cannot be made at all.
        let fabric = &mut h.shell.fabric;
        fabric.parts.last_mut().unwrap().half = [f32::NAN; 3];
        assert_eq!(written(&h, any), corners, "{name}");
    }
}

#[test]
fn a_house_with_built_ins_passes_the_inspection() {
    for (name, plans, choices) in houses(12) {
        let wrong = inspect_tests::alone(&plans, choices, Site::SURVEY, ALONE.most);
        assert_eq!(wrong, [""; 0], "{name}");
    }
}

/// A line for each solid, piece of furniture and lamp of the house in a plan
/// file, for a picture without the game.
#[test]
#[ignore = "needs PANDAMART_MANSION_PLAN and PANDAMART_MANSION_SOLIDS"]
fn write_the_solids_of_a_plan_file() {
    let path = std::env::var("PANDAMART_MANSION_PLAN").unwrap();
    let plans = architect::plan_file(&path, None).unwrap();
    let lot = plot::chosen(&plans).unwrap();
    let here = lot.as_ref().map_or(Site::SURVEY, |l| l.site);
    let plans = lot.as_ref().map_or(plans, |l| l.plans.clone());
    let layouts = architect::file_layouts(&path, None).unwrap();
    let choices = preview::surveyed(&layouts, Some(&path), None).unwrap();
    let start = std::time::Instant::now();
    let most = Most::asked(|name| std::env::var(name).ok());
    let h = resolve(&plans, choices, here, Caps { most, ..ALONE }).unwrap();
    println!("planned in {} ms", start.elapsed().as_millis());
    let start = std::time::Instant::now();
    let parts = made(&h).0.len();
    let time = start.elapsed().as_millis();
    println!("{parts} parts of built-ins in {time} ms of these");
    let start = std::time::Instant::now();
    let built = mesh::build(&h.shell.fabric.parts, true).unwrap();
    println!("meshes made in {} ms", start.elapsed().as_millis());
    println!("{}", h.report.join("\n"));
    let start = std::time::Instant::now();
    let mut out = String::new();
    for s in &built.storeys {
        let corners: usize = s.meshes.iter().map(|m| m.1.vertices.len()).sum();
        println!(
            "level {} boxes {} corners {corners} bytes {}",
            s.floor + 1,
            s.obstacles.len(),
            onemodel::packed(s).unwrap()
        );
        for (look, m) in &s.meshes {
            let [corners, triangles] = [m.vertices.len(), m.indices.len() / 3];
            println!("  mesh {look:?} {corners} corners {triangles} triangles");
        }
    }
    println!("packed in {} ms", start.elapsed().as_millis());
    for (level, p) in h.plans.iter().enumerate() {
        for (i, r) in p.rooms.iter().enumerate() {
            let [a, b] = [r.floor.min, r.floor.max];
            writeln!(out, "room {level} {i} {:?} {a:?} {b:?}", r.spec.kind).unwrap();
        }
    }
    let (shell, own) = split(&h);
    for (level, p) in h.plans.iter().enumerate() {
        let rooms = p
            .rooms
            .iter()
            .map(|r| (format!("{:?}", r.spec.kind), r.floor));
        for (kind, r) in rooms.chain(p.halls.iter().map(|r| ("Hall".to_string(), *r))) {
            let mine = own.iter().filter(|s| {
                let inside = |i: usize| r.min[i] < s.middle[i] && s.middle[i] < r.max[i];
                s.floor == level && inside(0) && inside(1)
            });
            let mine: Vec<_> = mine.copied().collect();
            let made = mesh::build(&mine, true).map(|m| {
                let all = m.storeys.iter().flat_map(|s| &s.meshes);
                all.map(|m| m.1.vertices.len()).sum::<usize>()
            });
            let stops = mine.iter().filter(|s| s.stops).count();
            println!(
                "level {} {kind}: {stops} boxes, {made:?} corners",
                level + 1
            );
        }
    }
    let shell = shell.len();
    for (i, s) in h.shell.fabric.parts.iter().enumerate() {
        let of = if i < shell { "shell" } else { "own" };
        let look = s.skins.iter().flatten().next().map(|s| s.look);
        writeln!(
            out,
            "solid {of} {} {} {} {look:?} {:?} {:?} {:?}",
            s.floor, s.drawn, s.stops, s.middle, s.half, s.axes
        )
        .unwrap();
    }
    for p in h.shell.furnishings.iter().flatten() {
        if let Some(b) = rooms::bounds(&p.prop) {
            writeln!(out, "piece {} {} {b:?}", p.level, p.name).unwrap();
        }
    }
    for l in &h.lights {
        let at: [f32; 3] = std::array::from_fn(|i| l.position()[i] - ORIGIN[i]);
        let (color, range, power) = l.source();
        writeln!(out, "lamp {at:?} {color:?} {range} {power}").unwrap();
    }
    std::fs::write(std::env::var("PANDAMART_MANSION_SOLIDS").unwrap(), out).unwrap();
}
