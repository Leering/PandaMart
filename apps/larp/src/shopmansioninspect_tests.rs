//! The inspection of a finished house, with every ray of it, but without the
//! game: what stops the player is known as boxes here. The house of single
//! parts passes in the game, so it has to pass here too, and the one with a
//! model for each floor has to give the same answers.
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use super::super::architect;
use super::super::mansionplan::{Axis, Door, Entrance, Rect};
use super::super::onemodel::mesh;
use super::super::plots::{PLOTS, Plot};
use super::fabric::tests::Body;
use super::house::{
    self, Caps, Choices, House,
    tests::{GAME, control},
};
use super::models::Most;
use super::property::drawings;
use super::site::{Site, Stand};
use super::*;

type Point = [f32; 3];
type Id = [u64; 2];

/// Sees nothing, for an inspection which only counts.
pub(super) struct Blind;

impl Eyes for Blind {
    fn strike(&self, _: Point, _: Point) -> Option<(Id, Point)> {
        unreachable!("a trusted house needs no ray")
    }

    fn place(&self, _: Id) -> Point {
        unreachable!("a trusted house is not measured")
    }

    fn model(&self, _: Id) -> u64 {
        unreachable!("a trusted house is not measured")
    }

    fn show(&self, _: Id, _: bool) {}
}

/// Half of what the glass of a pane was found to be thick, in metres
/// (HomeScout 20261222-141748-655: hits up to 6 mm from its middle).
const SHEET: f32 = 0.006;

/// Boxes in metres of the drawing, each with the object it belongs to.
struct Boxes {
    stand: Stand,
    all: Vec<(Id, Body)>,
    props: Vec<Prop>,
}

impl Eyes for Boxes {
    fn strike(&self, from: Point, to: Point) -> Option<(Id, Point)> {
        let ends = [from, to].map(|p| self.stand.drawn(p));
        let [a, b]: [Point; 2] = ends.map(|p| std::array::from_fn(|i| p[i] - ORIGIN[i]));
        let way: Point = std::array::from_fn(|i| b[i] - a[i]);
        let long = way.iter().map(|v| v * v).sum::<f32>().sqrt();
        let way = way.map(|v| v / long);
        let met = self.all.iter().filter_map(|(id, body)| {
            // The title sees no face from behind.
            let far = body.meets(a, way, long)?;
            (far > 0.).then_some((*id, far))
        });
        let mut first = met.min_by(|a, b| a.1.total_cmp(&b.1));
        // Flat ground at the height of the street.
        if way[2] < 0. {
            let far = (-self.stand.site.drop() - a[2]) / way[2];
            if far > 0. && far < first.map_or(long, |f| f.1) {
                first = Some(([0; 2], far));
            }
        }
        let (id, far) = first?;
        let at = std::array::from_fn(|i| a[i] + way[i] * far + ORIGIN[i]);
        Some((id, self.stand.point(at)))
    }

    fn place(&self, id: Id) -> Point {
        self.props.iter().find(|p| p.entity == id).unwrap().at
    }

    fn model(&self, id: Id) -> u64 {
        self.props.iter().find(|p| p.entity == id).unwrap().model
    }

    fn show(&self, _: Id, _: bool) {}
}

/// Takes every floor and calls them 1, 2 and so on.
pub(super) struct Willing;

impl models::Title for Willing {
    fn ready(&self) -> Result<bool, models::Fail> {
        Ok(true)
    }

    fn write(&self, floor: &mesh::Storey) -> Result<u64, models::Fail> {
        Ok(floor.floor as u64 + 1)
    }

    fn room(&self, _: &[u64]) -> Result<(), models::Fail> {
        Ok(())
    }

    fn known(&self, _: u64) -> Result<bool, models::Fail> {
        Ok(true)
    }
}

/// What the inspection of a house writes into the log. With models, one of
/// their boxes can be `gone`.
fn inspected(
    (plans, choices, site): (&[Plan], Choices, Site),
    caps: Caps,
    gone: Option<usize>,
) -> Vec<String> {
    let models = caps.models;
    let patience = if models { TALL_PATIENCE } else { PATIENCE };
    let house = house::resolve(plans, choices, site, caps).unwrap();
    let House { stand, .. } = house;
    let sets = house.shell.furnishings.iter().flatten();
    let furniture: Vec<_> = sets.map(|f| f.prop).collect();
    let mut all = Vec::new();
    let floors = if models {
        let built = mesh::build(&house.shell.fabric.parts, true).unwrap();
        for (i, s) in built.storeys.iter().enumerate() {
            all.extend(s.obstacles.iter().map(|o| {
                let body = Body {
                    middle: std::array::from_fn(|i| s.origin[i] + o.middle[i]),
                    half: o.half,
                    axes: o.axes,
                    of: None,
                };
                ([i as u64 + 1, 0], body)
            }));
        }
        if let Some(i) = gone {
            all.remove(i);
        }
        models::write(&house, &Willing, false).unwrap()
    } else {
        Vec::new()
    };
    let mut trial = Trial::default();
    trial.stage(house, floors, false, 120., patience, 0);
    let props = trial.standing(0, |_| false);
    // As they are drawn, but for the models, which are in it already.
    let seen = trial.staged.seen(&props);
    for (p, q) in props.iter().zip(&seen).filter(|(p, _)| p.model > 10) {
        let drawn = Extra {
            model: q.model,
            at: q.at,
            heading: q.heading,
            nosnap: q.nosnap,
            tilt: q.tilt,
            pitch: q.pitch,
            scale: q.scale,
            ..Extra::PLAIN
        };
        // The rays of an inspection stay clear of the furniture.
        let loose = furniture.iter().any(|f| f.model == q.model && f.at == q.at);
        // A pane stops a player at its sheet, not at the depth of its frame.
        let pane = sheet::Pane::of(q.model).is_some();
        if (p.collision || pane) && !loose {
            all.extend(Body::leaf(&drawn).map(|mut b| {
                if pane {
                    let thin = b.half.iter_mut().min_by(|a, b| a.total_cmp(b));
                    *thin.unwrap() = SHEET;
                }
                (p.entity, b)
            }));
        }
    }
    let eyes = Boxes { stand, all, props };
    let log = Log::default();
    let to = log.clone();
    let writer = tracing_subscriber::fmt()
        .with_ansi(false)
        .with_writer(move || to.clone())
        .finish();
    tracing::subscriber::with_default(writer, || {
        for now in (0..patience).step_by(100) {
            trial.examine(&eyes, &eyes.props, now);
            if trial.survey.is_none() {
                break;
            }
        }
    });
    assert!(trial.survey.is_none(), "it never ends");
    let text = String::from_utf8(log.0.lock().unwrap().clone()).unwrap();
    let line = |l: &str| Some(l.split_once("mansion trial: ")?.1.to_owned());
    let mut lines: Vec<_> = text.lines().filter_map(line).collect();
    lines.push(format!("{} floors found sound", trial.checked_levels));
    trial.leave();
    lines
}

#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<u8>>>);

impl std::io::Write for Log {
    fn write(&mut self, text: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend(text);
        Ok(text.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// The lines of a log which tell of a fault. The boxes of the stairs made of
/// single parts are not known here, so nothing can stand on those.
fn faults(lines: &[String], models: bool) -> Vec<&String> {
    let bad = |l: &&String| {
        ["missed", "rejected", "timeout", "glass: "]
            .iter()
            .any(|w| l.starts_with(w))
            && (models || !l.starts_with("missed stair"))
    };
    lines.iter().filter(bad).collect()
}

/// What is wrong with a house of models alone, which has no other kind.
pub(super) fn alone(plans: &[Plan], choices: Choices, site: Site, most: Most) -> Vec<String> {
    let caps = Caps {
        models: true,
        alone: true,
        most,
        ..GAME
    };
    let lines = inspected((plans, choices, site), caps, None);
    let mut all: Vec<_> = faults(&lines, true).into_iter().cloned().collect();
    let whole = format!("{} floors found sound", plans.len());
    all.extend(lines.last().filter(|l| **l != whole).cloned());
    all
}

/// The upper floor of the control house four times, with four flights.
#[test]
fn a_tall_house_of_models_alone_passes_the_inspection() {
    let mut plans = control();
    plans.resize(5, plans[1].clone());
    let on = plot::on(&PLOTS[0], &plans).unwrap();
    for (plans, site) in [(&plans, Site::SURVEY), (&on.plans, on.site)] {
        assert_eq!(alone(plans, Choices::default(), site, Most::USUAL), [""; 0]);
    }
}

/// Both kinds of a house, and what is wrong with either.
fn compare(name: &str, plans: &[Plan], choices: Choices, site: Site) -> usize {
    let mut wrong = 0;
    for models in [false, true] {
        let lines = inspected((plans, choices, site), Caps { models, ..GAME }, None);
        let all = faults(&lines, models);
        let what = |start: &str| lines.iter().find(|l| l.starts_with(start));
        println!(
            "{name}, {}: {} faults, {:?}, {:?}, {:?}, {}",
            if models { "models" } else { "single" },
            all.len(),
            what("checked floors"),
            what("stairs checked"),
            what("deck edges"),
            lines.last().unwrap()
        );
        for l in all.iter().take(8) {
            println!("  {l}");
        }
        let whole = lines.last() == Some(&format!("{} floors found sound", plans.len()));
        wrong += all.len() + usize::from(models && !whole);
    }
    wrong
}

#[test]
fn a_house_with_models_passes_the_inspection_of_one_without() {
    let on = plot::on(&PLOTS[0], &control()).unwrap();
    let auto = Choices::default();
    assert_eq!(compare("test field", &control(), auto, Site::SURVEY), 0);
    assert_eq!(compare(PLOTS[0].id, &on.plans, auto, on.site), 0);
}

#[test]
fn a_model_with_a_box_too_few_is_found_out() {
    let plans = control();
    let house = house::resolve(&plans, Choices::default(), Site::SURVEY, GAME).unwrap();
    let built = mesh::build(&house.shell.fabric.parts, true).unwrap();
    let all: Vec<_> = built.storeys.iter().flat_map(|s| &s.obstacles).collect();
    // The largest floor, and the longest wall which is as high as a storey.
    for high in [false, true] {
        let of = (0..all.len()).filter(|&i| (all[i].half[2] > 1.2) == high);
        let long = |&i: &usize| all[i].half[0].max(all[i].half[1]);
        let i = of.max_by(|a, b| long(a).total_cmp(&long(b))).unwrap();
        let of = (&plans[..], Choices::default(), Site::SURVEY);
        let caps = Caps {
            models: true,
            ..GAME
        };
        let lines = inspected(of, caps, Some(i));
        let found = faults(&lines, true).len();
        println!(
            "without {:.2?} {:.2?}: {found} faults",
            all[i].middle, all[i].half
        );
        assert!(found > 0);
    }
}

/// Every drawing on a real plot or on the test field: `part` of 2 of them.
fn all_on(plot: Option<&'static Plot>, part: usize) {
    let (mut seen, mut wrong) = (0, 0);
    for d in drawings().into_iter().skip(part).step_by(2) {
        let (plans, site) = match plot.map(|p| plot::on(p, &d.plans)) {
            Some(Ok(l)) => (l.plans, l.site),
            Some(Err(_)) => continue,
            None => (d.plans, Site::SURVEY),
        };
        let auto = Choices::default();
        if house::resolve(&plans, auto, site, GAME).is_ok() {
            let name = format!("{} {}", plot.map_or("test field", |p| p.id), d.seed);
            wrong += compare(&name, &plans, auto, site);
            seen += 1;
        }
    }
    println!("{seen} houses");
    assert!(seen > 5 && wrong == 0, "{wrong} in {seen} houses");
}

#[test]
fn every_drawing_with_models_passes_at_watson_a() {
    all_on(Some(&PLOTS[0]), 0);
}

#[test]
fn every_drawing_with_models_passes_at_watson_b() {
    all_on(Some(&PLOTS[0]), 1);
}

#[test]
fn every_drawing_with_models_passes_on_the_test_field_a() {
    all_on(None, 0);
}

#[test]
fn every_drawing_with_models_passes_on_the_test_field_b() {
    all_on(None, 1);
}

/// The hidden part in a thin wall: 0.10 m, and behind a wall tank as deep as the
/// outside wall beside it.
fn core(s: &&mesh::Solid) -> bool {
    !s.drawn && s.half[2] > 1.7
}

/// The hidden part under a thin plate of the ground floor.
fn footing(s: &&mesh::Solid) -> bool {
    !s.drawn && s.floor == 0 && (s.half[2] - 0.06).abs() < 1e-4
}

/// One sees the same with these parts and without them, also where a wall ends
/// free. `mesh::build` makes one edge of two which are less than `mesh::JOIN`
/// steps apart. Where one of them is the joint between two pictures on a wall
/// and the other the edge of a hidden part, that joint may move by less than
/// that. The outline of every surface stays the same to the last step.
#[test]
fn nobody_sees_the_hidden_part_of_a_thin_wall() {
    let (mut cores, mut floors, mut moved) = (0, 0, Vec::new());
    for (name, h) in both_sides() {
        let all = &h.shell.fabric.parts;
        let own = |s: &&mesh::Solid| core(s) || footing(s);
        let without: Vec<_> = all.iter().filter(|s| !own(s)).copied().collect();
        cores += all.len() - without.len();
        let [with, without] = [all, &without].map(|p| mesh::build(p, true).unwrap().storeys);
        assert_eq!(with.len(), without.len());
        for (a, b) in with.iter().zip(&without) {
            floors += 1;
            assert_eq!((a.origin, a.min, a.max), (b.origin, b.min, b.max));
            assert_eq!(a.meshes.len(), b.meshes.len());
            for ((look, a), (other, b)) in a.meshes.iter().zip(&b.meshes) {
                assert_eq!(look, other);
                if a == b {
                    continue;
                }
                assert_eq!(a.vertices.len(), b.vertices.len(), "{name} {look:?}");
                assert!(outline(a) == outline(b), "{name} {look:?}: another outline");
                let far = [(a, b), (b, a)].map(|(a, b)| farthest(a, b));
                let far = far[0].max(far[1]);
                assert!(
                    far < mesh::JOIN,
                    "{name} {look:?}: a joint moved {far} steps"
                );
                moved.push((name.clone(), *look, far));
            }
        }
    }
    println!("{cores} hidden parts, {floors} floors, a joint moved in {moved:?}");
    assert!(cores > 1_000 && moved.len() * 20 < floors);
}

/// A corner in the steps of `mesh::build`.
fn stepped(v: &mesh::Vertex) -> [i32; 3] {
    v.at.map(|c| (f64::from(c) / mesh::STEP).round() as i32)
}

/// The longest way from a corner of `a` to the nearest one of `b`, along one
/// axis and in steps.
fn farthest(a: &mesh::Model, b: &mesh::Model) -> i32 {
    let [a, b] = [a, b].map(|m| m.vertices.iter().map(stepped).collect::<Vec<_>>());
    let off = |p: &[i32; 3], q: &[i32; 3]| (0..3).map(|i| (p[i] - q[i]).abs()).max();
    let far = |p: &[i32; 3]| b.iter().filter_map(|q| off(p, q)).min();
    a.iter().filter_map(far).max().unwrap()
}

/// A line on a surface which looks along the first three numbers.
type Line = ([i32; 3], [[i32; 3]; 2]);

/// The outline of every surface of a mesh. Each side of a triangle counts along
/// its line, and where two triangles meet both cancel, so a joint within a
/// surface is no part of it.
fn outline(m: &mesh::Model) -> BTreeMap<(Line, i32), i32> {
    let mut out = BTreeMap::new();
    for t in m.indices.chunks(3) {
        let t = [t[0], t[1], t[2]].map(|i| &m.vertices[usize::from(i)]);
        let at = t.map(stepped);
        let normal = t[0].normal.map(|v| (v * 1e4).round() as i32);
        for n in 0..3 {
            let (a, b) = (at[n], at[(n + 1) % 3]);
            let turned: Vec<usize> = (0..3).filter(|&i| a[i] != b[i]).collect();
            if let [i] = turned[..] {
                // Along an axis: where it lies, and both of its ends on it.
                let mut line = a;
                line[i] = i32::MAX;
                let line = (normal, [line, line]);
                *out.entry((line, a[i])).or_insert(0) += 1;
                *out.entry((line, b[i])).or_insert(0) -= 1;
            } else {
                let line = (normal, [a.min(b), a.max(b)]);
                *out.entry((line, 0)).or_insert(0) += if a < b { 1 } else { -1 };
            }
        }
    }
    out.retain(|_, n| *n != 0);
    out
}

#[test]
fn an_outline_leaves_out_the_joints_and_nothing_else() {
    let wall = |ends: &[f32]| -> Vec<mesh::Solid> {
        let skin = fabric::white(1.);
        let one = |w: &[f32]| {
            let half = [(w[1] - w[0]) * 0.5, 0.1, 1.];
            mesh::Solid {
                middle: [(w[0] + w[1]) * 0.5, 0., 1.],
                half,
                ..fabric::slab(
                    0,
                    Rect {
                        min: [0.; 2],
                        max: [1.; 2],
                    },
                    [0., 1.],
                    skin,
                )
            }
        };
        ends.windows(2).map(one).collect()
    };
    let seen = |ends: &[f32]| {
        let house = mesh::build(&wall(ends), true).unwrap();
        outline(&house.storeys[0].meshes[0].1)
    };
    let one = seen(&[0., 3.]);
    assert!(!one.is_empty());
    assert!(one == seen(&[0., 1., 3.]) && one == seen(&[0., 1.001, 3.]));
    assert!(one != seen(&[0., 3.001]) && one != seen(&[0.001, 3.]));
}

/// The doors of the garage are in the model and seen from both sides, but no
/// box of it stands in their openings. The posts reach 0.13 m into them at most,
/// as in the house of single parts (`property::blocked`).
#[test]
fn a_car_drives_through_the_garage_doors_of_a_model() {
    /// The boxes of these parts in the way from `lo` to `hi`.
    fn boxes(parts: &[mesh::Solid], [lo, hi]: [Point; 2]) -> usize {
        let ground = &mesh::build(parts, true).unwrap().storeys[0];
        let meets = |o: &&mesh::Obstacle| {
            let middle: Point = std::array::from_fn(|i| ground.origin[i] + o.middle[i]);
            (0..3).all(|i| middle[i] - o.half[i] < hi[i] && lo[i] < middle[i] + o.half[i])
        };
        let square = ground.obstacles.iter().filter(|o| o.axes == mesh::SQUARE);
        square.filter(meets).count()
    }
    let mut doors = 0;
    for (name, h) in both_sides() {
        let parts = &h.shell.fabric.parts;
        let rest: Vec<_> = h.shell.fabric.rest(&h.shell).collect();
        for d in &h.plans[0].doors {
            if !matches!(d.entrance, Entrance::Vehicle(_)) {
                continue;
            }
            doors += 1;
            let along = usize::from(d.span.axis == Axis::Y);
            let mut way = [[0., 0., 0.05], [0., 0., 2.6]];
            (way[0][along], way[1][along]) = (d.span.low + 0.13, d.span.high - 0.13);
            (way[0][1 - along], way[1][1 - along]) = (d.span.at - 2., d.span.at + 2.);
            assert_eq!(boxes(parts, way), 0, "{name}: before {:?}", d.span);
            // Its door is one drawn part in the line of the wall, which has a
            // picture on the outside and on the inside.
            let near = |s: &&mesh::Solid, at: Point| {
                let inside = |i: usize| (at[i] - s.middle[i]).abs() < s.half[i];
                let line = (s.middle[1 - along] - d.span.at).abs() < 0.13;
                s.drawn && !s.stops && inside(along) && inside(2) && line
            };
            for i in 0..9 {
                let mut at = [0.; 3];
                at[along] = d.span.low + (d.span.high - d.span.low) * (i % 3 + 1) as f32 / 4.;
                at[2] = [0.1, 1.5, 3.][i / 3];
                let door = parts.iter().find(|s| near(s, at));
                let door = door.unwrap_or_else(|| panic!("{name}: no door at {at:.2?}"));
                let sides = [2 * (1 - along), 2 * (1 - along) + 1];
                assert!(sides.iter().all(|&n| door.skins[n].is_some()));
            }
            // None of them is left as an object.
            let left = rest.iter().filter_map(facade::bounds).any(|(_, [a, b])| {
                (0..3).all(|i| a[i] < way[1][i] && way[0][i] < b[i])
                    && b[1 - along] - a[1 - along] < 0.3
            });
            assert!(!left, "{name}: an object stands in {:?}", d.span);
            // The count finds a door which would stop the car.
            if name.starts_with("control") {
                let mut shut = parts.clone();
                for s in &mut shut {
                    s.stops |= (s.middle[1 - along] - d.span.at).abs() < 0.13;
                }
                assert!(boxes(&shut, way) > 0);
            }
        }
    }
    println!("{doors} doors of garages");
    assert!(doors > 100);
}

/// How far a car gets from the line of a garage door to the next box.
fn behind_the_doors(parts: &[mesh::Solid], d: &Door, plan: &Plan) -> f32 {
    let along = usize::from(d.span.axis == Axis::Y);
    let across = 1 - along;
    let r = plan.garage.floor;
    let into = if r.min[across] + r.max[across] > 2. * d.span.at {
        1.
    } else {
        -1.
    };
    let x = (d.span.low + d.span.high) * 0.5;
    let ground = &mesh::build(parts, true).unwrap().storeys[0];
    let square = ground.obstacles.iter().filter(|o| o.axes == mesh::SQUARE);
    let faces = square.filter_map(|o| {
        let end = |i: usize, by: f32| ground.origin[i] + o.middle[i] + by * o.half[i];
        let meets = end(along, -1.) < x + 0.9 && x - 0.9 < end(along, 1.);
        let level = end(2, -1.) < 1.5 && 0.3 < end(2, 1.);
        let far = (end(across, -into) - d.span.at) * into;
        (meets && level && far > 0.5).then_some(far)
    });
    faces.fold(f32::INFINITY, f32::min)
}

/// The parts which stop the player in a model leave every doorway of a room as
/// wide as it is drawn, half a metre before and behind it as well. The hidden
/// ones narrow no door of the house or the garage either. No object
/// with a collision of its own starts inside the hidden one of a thin wall which
/// did not start inside the hidden guard of the house of single parts.
#[test]
fn a_model_leaves_every_doorway_as_wide_as_it_is_drawn() {
    let (mut doors, mut outer, mut cores) = (0, 0, 0);
    let houses = drawings().into_iter().map(|d| (d.seed, d.plans));
    for (seed, plans) in houses.chain([(0, control())]) {
        let Ok(h) = house::resolve(&plans, Choices::default(), Site::SURVEY, GAME) else {
            continue;
        };
        let parts = &h.shell.fabric.parts;
        let loose: Vec<_> = h.shell.fabric.rest(&h.shell).collect();
        let stays = |p: &Extra| loose.iter().any(|q| q.model == p.model && q.at == p.at);
        let guards = h.shell.pieces.iter().filter(|p| p.collision && !stays(p));
        let guards: Vec<_> = guards.filter_map(facade::bounds).collect();
        for s in parts.iter().filter(core) {
            cores += 1;
            let corner =
                |by: f32| -> Point { std::array::from_fn(|i| s.middle[i] + by * s.half[i]) };
            let own = [corner(-1.), corner(1.)];
            let meets = |[lo, hi]: &[Point; 2], [a, b]: &[Point; 2]| {
                (0..3).all(|i| lo[i] + 0.002 < b[i] && a[i] + 0.002 < hi[i])
            };
            for p in loose.iter().filter(|p| p.collision) {
                let Some((_, at)) = facade::bounds(p) else {
                    continue;
                };
                if meets(&own, &at) && !guards.iter().any(|(_, g)| meets(g, &at)) {
                    panic!(
                        "seed {seed}: {:x} {:?} {at:.3?} starts in {own:.3?}",
                        p.model, p.role
                    );
                }
            }
        }
        for (level, plan) in h.plans.iter().enumerate() {
            let base = level as f32 * WALL_HEIGHT;
            for d in &plan.doors {
                let along = usize::from(d.span.axis == Axis::Y);
                let mut way = [[0.; 3], [0.; 3]];
                (way[0][along], way[1][along]) = (d.span.low + 0.002, d.span.high - 0.002);
                (way[0][1 - along], way[1][1 - along]) = (d.span.at - 0.5, d.span.at + 0.5);
                (way[0][2], way[1][2]) = (base + 0.1, base + 2.1);
                // What is left free between the parts, without the hidden ones
                // and with them.
                let free = |hidden: bool| {
                    let stops = parts.iter().filter(|s| s.stops && s.axes == mesh::SQUARE);
                    let mut open = [way[0][along], way[1][along]];
                    let middle = (open[0] + open[1]) * 0.5;
                    for s in stops.filter(|s| hidden || s.drawn) {
                        let [lo, hi] = [-1., 1.].map(|by| -> Point {
                            std::array::from_fn(|i| s.middle[i] + by * s.half[i])
                        });
                        if (0..3).all(|i| lo[i] < way[1][i] && way[0][i] < hi[i]) {
                            if s.middle[along] < middle {
                                open[0] = open[0].max(hi[along]);
                            } else {
                                open[1] = open[1].min(lo[along]);
                            }
                        }
                    }
                    open
                };
                let [seen, all] = [false, true].map(free);
                let what = (d.entrance, d.span);
                assert_eq!(seen, all, "{seed} level {level} {what:?}");
                // The stone beside an outer door may narrow it a little.
                if matches!(d.entrance, Entrance::Room(_)) {
                    doors += 1;
                    assert_eq!(
                        all,
                        [way[0][along], way[1][along]],
                        "{seed} {level} {what:?}"
                    );
                } else {
                    outer += 1;
                }
            }
        }
    }
    println!("{doors} doorways inside, {outer} outside, {cores} hidden parts");
    assert!(doors > 60 && outer > 100 && cores > 200);
}

/// Every drawing and the house of the survey as models, as drawn and with left
/// and right exchanged, so each garage stands on both sides.
fn both_sides() -> Vec<(String, House)> {
    let mut out = Vec::new();
    let houses = drawings()
        .into_iter()
        .map(|d| (d.seed.to_string(), d.plans));
    for (name, plans) in houses.chain([("control".to_owned(), control())]) {
        out.extend(turned(&name, &plans, Choices::default(), Site::SURVEY));
    }
    out
}

fn turned(name: &str, plans: &[Plan], choices: Choices, site: Site) -> Vec<(String, House)> {
    let other: Result<Vec<_>, _> = plans.iter().map(Plan::mirrored).collect();
    let sides = [("", Some(plans.to_vec())), (" turned", other.ok())];
    let build = |(side, plans): (&str, Option<Vec<Plan>>)| {
        let h = house::resolve(&plans?, choices, site, GAME).ok()?;
        Some((format!("{name}{side}"), h))
    };
    sides.into_iter().filter_map(build).collect()
}

/// What the walls of a house are found to be.
struct Thin {
    tried: usize,
    /// By their place the walls which only a hidden part makes thick enough,
    /// and how thick the thinnest of them would be.
    saved: BTreeMap<&'static str, (usize, f32)>,
    least: f32,
    weak: Vec<String>,
    /// The ones of the stairs, which are left out.
    guards: usize,
}

impl Thin {
    fn new() -> Self {
        Self {
            tried: 0,
            saved: BTreeMap::new(),
            least: f32::INFINITY,
            weak: Vec::new(),
            guards: 0,
        }
    }

    fn print(&self, name: &str) {
        println!(
            "{name}: {} places, the thinnest {:.3} m, {} weak, {} guards of stairs left out",
            self.tried,
            self.least,
            self.weak.len(),
            self.guards
        );
        for (place, (n, least)) in &self.saved {
            println!("  {place}: {n}, without a hidden part from {least:.3} m");
        }
        self.weak.iter().take(12).for_each(|w| println!("  {w}"));
    }
}

/// Measures the parts of every wall thinner than 0.10 m, with what stands within
/// 0.35 m of it. Nobody has tried a thinner box than 0.30 m in the game yet, so
/// this holds them to what the hidden guards of the house of single parts have.
/// The guards beside the glass of the stairs have 0.01 m and are left out: the
/// camera stops at them, and it must not where nothing is to be seen, which
/// `the_camera_meets_no_guard_where_nothing_stands_today` holds them to.
/// The finished boxes have 0.096 m, because `mesh::build` takes 2 mm off every
/// upright face. Left out is the last 0.15 m of an inside wall before an outside
/// wall, where nobody fits.
fn thin_walls(name: &str, h: &House, out: &mut Thin) {
    let stairs = h.shell.climb.openings();
    let parts = h.shell.fabric.parts.iter();
    let walls: Vec<(&mesh::Solid, [Point; 2])> = parts
        .filter(|s| s.stops && s.axes == mesh::SQUARE && s.half[2] > 0.5)
        .map(|s| {
            let corner = |by: f32| std::array::from_fn(|i| s.middle[i] + by * s.half[i]);
            (s, [corner(-1.), corner(1.)])
        })
        .collect();
    for (part, [lo, hi]) in &walls {
        let level = part.floor;
        let along = usize::from(hi[1] - lo[1] > hi[0] - lo[0]);
        let across = 1 - along;
        let middle = part.middle;
        if hi[across] - lo[across] > 0.099 {
            continue;
        }
        let near =
            |r: &Rect| (0..2).all(|i| r.min[i] - 0.2 < middle[i] && middle[i] < r.max[i] + 0.2);
        if !part.drawn && stairs.iter().any(|(_, r)| near(r)) {
            out.guards += 1;
            continue;
        }
        let plan = &h.plans[level.min(h.plans.len() - 1)];
        let beside = plan.doors.iter().map(|d| d.span).any(|d| {
            let [a, b] = [d.low, d.high].map(|e| (middle[across] - e).abs());
            usize::from(d.axis == Axis::Y) == across
                && a.min(b) < 0.15
                && lo[along] - 0.1 < d.at
                && d.at < hi[along] + 0.1
        });
        let house = plan.house;
        let within =
            |i: usize, by: f32| house.min[i] + by < middle[i] && middle[i] < house.max[i] - by;
        let short = hi[along] - lo[along] < 0.66;
        let place = match () {
            () if stairs.iter().any(|(_, r)| near(r)) => "stairs",
            () if beside => "on edge beside a door",
            () if short && !within(across, 0.3) => "narrow post",
            () if !within(0, -0.3) || !within(1, -0.3) => "garage wall",
            () if !within(across, 0.3) => "behind a wall tank",
            () => "inside wall",
        };
        let mut alone = f32::INFINITY;
        let n = ((hi[along] - lo[along]) / 0.1).ceil() as usize;
        for k in 0..n {
            let v = lo[along] + (hi[along] - lo[along]) * (k as f32 + 0.5) / n as f32;
            let end = |e: f32, side: f32| (0. ..0.15).contains(&((v - e) * side));
            let ends = end(house.min[along], 1.) || end(house.max[along], -1.);
            if place == "inside wall" && ends {
                continue;
            }
            let base = level as f32 * WALL_HEIGHT;
            let heights = [base + 0.3, base + 1., base + 1.7, middle[2]];
            for z in heights.into_iter().filter(|z| lo[2] < *z && *z < hi[2]) {
                // How much of the way through is solid.
                let thick = |hidden: bool| {
                    let mut solid: Vec<[f32; 2]> = walls
                        .iter()
                        .filter(|(p, _)| hidden || p.drawn)
                        .map(|w| &w.1)
                        .filter(|[a, b]| a[along] < v && v < b[along] && a[2] < z && z < b[2])
                        .map(|[a, b]| {
                            let around = [middle[across] - 0.35, middle[across] + 0.35];
                            [a, b].map(|c| c[across].clamp(around[0], around[1]))
                        })
                        .collect();
                    solid.sort_by(|a, b| a[0].total_cmp(&b[0]));
                    let mut reached = f32::NEG_INFINITY;
                    let new = |[a, b]: &[f32; 2]| {
                        let new = (b - a.max(reached)).max(0.);
                        reached = reached.max(*b);
                        new
                    };
                    solid.iter().map(new).sum::<f32>()
                };
                let whole = thick(true);
                if whole < 0.099 {
                    out.weak.push(format!(
                        "{name} level {level}, {place}: {whole:.3} m at {v:.2} {z:.1} of {lo:.3?} {hi:.3?}"
                    ));
                }
                alone = alone.min(thick(false));
                out.least = out.least.min(whole);
                out.tried += 1;
            }
        }
        if part.drawn && alone < 0.099 {
            let (count, least) = out.saved.entry(place).or_insert((0, f32::INFINITY));
            (*count, *least) = (*count + 1, least.min(alone));
        }
    }
}

#[test]
fn a_wall_of_a_model_is_thick_enough_to_stop_a_runner() {
    let mut all = Thin::new();
    let mut garages = [0; 2];
    for (name, h) in both_sides() {
        let garage = h.plans[0].garage.floor;
        if garage.max[0] - garage.min[0] > 1. {
            garages[usize::from(name.ends_with("turned"))] += 1;
        }
        thin_walls(&name, &h, &mut all);
    }
    all.print("all");
    println!("garages as drawn and turned: {garages:?}");
    assert!(all.weak.is_empty() && all.tried > 5_000);
    assert!(garages.iter().all(|&n| n > 10));
}

/// The rays to a wall which begin in a part of the model: all of them, how many
/// begin farther out instead, and where nothing is free before the wall.
fn buried(h: &House) -> (usize, usize, Vec<(usize, [f32; 2], [f32; 2])>) {
    let (mut all, mut moved, mut left) = (0, 0, Vec::new());
    for p in h.shell.probes.iter().filter(|p| p.across.is_some()) {
        all += 1;
        let mut out = *p;
        match out.before(&h.shell.fabric) {
            Some(by) if by > 0. => {
                moved += 1;
                let [[from, to], [before, end]] = [out.ray(), p.ray()];
                assert_eq!(to, end, "its end stays");
                let far = |q: Point| (0..2).map(|i| (q[i] - to[i]).abs()).sum::<f32>();
                assert!(far(from) > far(before), "{from:?} {before:?}");
            }
            Some(_) => {}
            None => {
                let mut from = p.at;
                let (axis, face) = p.across.unwrap();
                from[axis] += face + 0.22 * face.signum();
                left.push((p.level, p.at, from));
            }
        }
    }
    (all, moved, left)
}

/// A thicker wall may cost the inspection no wall. A ray which would begin in it
/// begins before it. Only rays which run along inside another wall are left out,
/// in a corner of the house or beside a side door to the garage.
#[test]
fn the_inspection_of_a_model_keeps_its_walls() {
    let (mut all, mut moved, mut left, mut corners) = (0, 0, 0, 0);
    for (name, h) in both_sides() {
        let (n, m, out) = buried(&h);
        for (level, at, from) in &out {
            let house = h.plans[(*level).min(h.plans.len() - 1)].house;
            let near = |i: usize| {
                let [a, b] = [house.min[i], house.max[i]].map(|e| (from[i] - e).abs());
                a.min(b) < 0.4
            };
            if near(0) && near(1) {
                corners += 1;
                continue;
            }
            let z = *level as f32 * WALL_HEIGHT + 1.4;
            let p = [from[0], from[1], z];
            let holds = |s: &&mesh::Solid| {
                s.stops && (0..3).all(|i| (p[i] - s.middle[i]).abs() < s.half[i])
            };
            let long = h.shell.fabric.parts.iter().filter(holds);
            let long = long
                .map(|s| s.half[0].max(s.half[1]) * 2.)
                .fold(0., f32::max);
            assert!(
                long > 2.,
                "{name} {level}: to {at:.2?} from {from:.2?} in {long:.2} m"
            );
        }
        assert!(out.len() * 20 < n, "{name}: {} of {n} left out", out.len());
        (all, moved, left) = (all + n, moved + m, left + out.len());
    }
    println!("{all} rays, {moved} begin farther out, {left} left out, {corners} in corners");
}

/// Places of a ground floor with the garage and the thickness at the thinnest,
/// from its face down as far as one part follows the other.
fn ground_floor(h: &House) -> (usize, f32) {
    let parts = h.shell.fabric.parts.iter();
    let parts: Vec<_> = parts
        .filter(|s| s.stops && s.axes == mesh::SQUARE)
        .collect();
    let end = |s: &mesh::Solid, i: usize, by: f32| s.middle[i] + by * s.half[i];
    let floors = parts.iter().filter(|s| {
        s.half[0].min(s.half[1]) > 0.5 && s.half[2] < 0.3 && end(s, 2, 1.).abs() < 0.05
    });
    let (mut tried, mut least) = (0, f32::INFINITY);
    for s in floors {
        for i in 0..9 {
            let [u, v] = [i / 3, i % 3].map(|n| (n as f32 - 1.) * 0.9);
            let (x, y, top) = (end(s, 0, u), end(s, 1, v), end(s, 2, 1.));
            let mut low = top;
            while let Some(q) = parts.iter().find(|q| {
                let over = [x, y]
                    .iter()
                    .enumerate()
                    .all(|(i, c)| end(q, i, -1.) < *c && *c < end(q, i, 1.));
                over && end(q, 2, -1.) < low - 1e-4 && end(q, 2, 1.) > low - 0.003
            }) {
                low = end(q, 2, -1.);
            }
            least = least.min(top - low);
            tried += 1;
        }
    }
    (tried, least)
}

/// A car stands on the ground floor of a model, with the garage.
#[test]
fn the_ground_floor_of_a_model_carries_a_car() {
    let (mut tried, mut least) = (0, f32::INFINITY);
    for (name, h) in both_sides() {
        let (n, thick) = ground_floor(&h);
        assert!(thick > 0.10, "{name}: {thick:.3} m");
        (tried, least) = (tried + n, least.min(thick));
    }
    println!("{tried} places, the thinnest {least:.3} m");
    assert!(tried > 2_000, "{tried}");
}

/// The house of a run, with what its plan file asks for. Without
/// LARP_MANSION_SITE it stands on the test field.
#[test]
#[ignore = "needs PANDAMART_MANSION_PLAN"]
fn the_house_of_a_plan_file_passes_in_both_kinds() {
    let path = std::env::var("PANDAMART_MANSION_PLAN").unwrap();
    let layouts = architect::file_layouts(&path, None).unwrap();
    let plans = architect::plan_file(&path, None).unwrap();
    let choices = preview::surveyed(&layouts, Some(&path), None).unwrap();
    let lot = plot::chosen(&plans).unwrap();
    let site = lot.as_ref().map_or(Site::SURVEY, |l| l.site);
    let plans = lot.map_or(plans, |l| l.plans);
    assert_eq!(compare(&path, &plans, choices, site), 0);
    let houses = turned("plan", &plans, choices, site);
    assert_eq!(houses.len(), 2, "both sides stand");
    for (name, h) in houses {
        let mut found = Thin::new();
        thin_walls(&name, &h, &mut found);
        found.print(&name);
        println!("  ground floor {:.3?}", ground_floor(&h));
        // From the line of the garage doors to the wall behind them.
        let parts = &h.shell.fabric.parts;
        let drawn: Vec<_> = parts.iter().filter(|s| !core(s)).copied().collect();
        for d in &h.plans[0].doors {
            if matches!(d.entrance, Entrance::Vehicle(_)) {
                let deep = [&drawn, parts].map(|p| behind_the_doors(p, d, &h.plans[0]));
                println!(
                    "  garage {:?} at {:.3}: {deep:.3?} m",
                    d.span.axis, d.span.at
                );
            }
        }
        let stay = h.shell.fabric.rest(&h.shell).count();
        println!("  {stay} of {} objects stay", h.shell.pieces.len());
        for s in mesh::build(&h.shell.fabric.parts, true).unwrap().storeys {
            let corners: usize = s.meshes.iter().map(|m| m.1.vertices.len()).sum();
            println!(
                "  floor {}: {} boxes, {corners} corners",
                s.floor,
                s.obstacles.len()
            );
        }
        let (all, moved, left) = buried(&h);
        println!(
            "  {all} rays, {moved} begin farther out, {} left out",
            left.len()
        );
        for (level, at, from) in left {
            println!("    level {level}: to {at:.2?} from {from:.2?}");
        }
        assert!(found.weak.is_empty() && ground_floor(&h).1 > 0.10);
    }
}
