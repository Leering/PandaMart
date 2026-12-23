use super::*;

const SMALL: Footprint = FOOTPRINTS[0];
const START: Point = [0., 0., 10.];

fn ground(z: f32) -> Option<Cell> {
    Some(Cell { z, above: HEADROOM, flags: 0 })
}

/// 161 m square around the origin, with what `cell` says at each sample.
fn field(cell: impl Fn(f32, f32) -> Option<Cell>) -> Field {
    let mut f = Field::around([0., 0.], 80.);
    for i in 0..f.cells.len() {
        let [x, y] = f.at(i);
        f.cells[i] = cell(x, y);
    }
    f
}

fn at_door(f: &Field, size: Footprint, door: [f32; 2], yaw: f32) -> Result<Fit, Refusal> {
    judge(f, &f.reached(START), size, door, yaw)
}

fn marked(flags: u8, inside: impl Fn(f32, f32) -> bool) -> Field {
    field(|x, y| ground(10.).map(|c| Cell { flags: if inside(x, y) { flags } else { 0 }, ..c }))
}

#[test]
fn level_ground_takes_every_house_on_two_steps() {
    let f = field(|_, _| ground(10.));
    for size in FOOTPRINTS {
        let fit = at_door(&f, size, [0., 0.], 0.).unwrap();
        assert_eq!((fit.street_z, fit.low, fit.high), (10., 10., 10.));
        assert!((fit.door[2] - 10.2).abs() < 1e-4);
        // The builder leaves out a flight of fewer than two rises of 0.17 m.
        assert!(fit.drop() > 0.17 && fit.drop() < 0.34);
        assert_eq!(fit.garage, [true, true]);
    }
}

#[test]
fn a_gentle_slope_sets_the_floor_and_a_steep_one_is_refused() {
    // The small house covers 22 m from the steps to the terrace. Samples lie
    // on even metres, so heights from y = -4 to y = 20 count.
    let slope = |s: f32| field(move |_, y| ground(10. + s * y));
    let fit = at_door(&slope(0.05), SMALL, [0., 0.], 0.).unwrap();
    assert!((fit.high - 11.).abs() < 1e-4 && (fit.door[2] - 11.2).abs() < 1e-4);
    assert!((fit.street_z - 9.8).abs() < 1e-4 && (fit.drop() - 1.4).abs() < 1e-3);
    // Turned round, the garden is downhill. The base has to reach it.
    let fit = at_door(&slope(0.05), SMALL, [0., 0.], 180.).unwrap();
    assert!((fit.low - 9.).abs() < 1e-3 && (fit.base_z() - 9.).abs() < 1e-3);
    assert!(fit.street_z > fit.low);
    match at_door(&slope(0.15), SMALL, [0., 0.], 0.) {
        Err(Refusal::Steep(drop)) => assert!((drop - 3.8).abs() < 1e-3, "{drop}"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_step_in_the_ground_counts_up_to_the_step_limit() {
    let step = |h: f32| field(move |_, y| ground(if y >= 10. { 10. + h } else { 10. }));
    let fit = at_door(&step(1.1), SMALL, [0., 0.], 0.).unwrap();
    assert!((fit.drop() - 1.3).abs() < 1e-3);
    // A wall 1.6 m high can be built over and not walked up.
    assert_eq!(at_door(&step(1.6), SMALL, [0., 0.], 0.), Err(Refusal::CutOff));
    // Two of 1 m can be walked and are too much for the steps.
    let two = field(|_, y| ground(10. + if y >= 8. { 1. } else { 0. } + if y >= 12. { 1. } else { 0. }));
    assert!(matches!(at_door(&two, SMALL, [0., 0.], 0.), Err(Refusal::Steep(d)) if (d - 2.2).abs() < 1e-3));
}

#[test]
fn water_roads_buildings_and_objects_refuse_the_house() {
    let near = |x: f32, y: f32| x.abs() < 1.5 && (y - 8.).abs() < 1.5;
    for (flag, why) in
        [(WATER, Refusal::Water), (ROAD, Refusal::Road), (INDOORS, Refusal::Building), (OBJECT, Refusal::Object)]
    {
        assert_eq!(at_door(&marked(flag, near), SMALL, [0., 0.], 0.), Err(why));
        // The same thing 30 m to the side is in nobody's way.
        assert!(at_door(&marked(flag, |x, y| near(x - 30., y)), SMALL, [0., 0.], 0.).is_ok());
    }
    let low_branch = field(|x, y| ground(10.).map(|c| Cell { above: if near(x, y) { 5 } else { HEADROOM }, ..c }));
    assert_eq!(at_door(&low_branch, SMALL, [0., 0.], 0.), Err(Refusal::Object));
}

#[test]
fn a_missing_sample_or_the_edge_of_the_survey_refuses_the_house() {
    let hole = field(|x, y| if x == 4. && y == 10. { None } else { ground(10.) });
    assert_eq!(at_door(&hole, SMALL, [0., 0.], 0.), Err(Refusal::Unmeasured));
    assert!(at_door(&hole, SMALL, [40., 0.], 0.).is_ok());
    let f = field(|_, _| ground(10.));
    assert_eq!(at_door(&f, SMALL, [0., 70.], 0.), Err(Refusal::Unmeasured));
    assert_eq!(at_door(&f, SMALL, [0., -70.], 0.), Err(Refusal::Unmeasured));
    assert!(at_door(&f, SMALL, [0., -66.], 0.).is_ok());
}

#[test]
fn ground_that_is_not_loaded_differs_from_ground_that_is_not_there() {
    // Two single gaps, as at Star Point, and one block of 40 m.
    let single = |x: f32, y: f32| (x == 4. && y == 10.) || (x == -40. && y == -40.);
    let block = |x: f32, y: f32| x >= 40. && y >= 40.;
    let mut f = field(|x, y| if single(x, y) || block(x, y) { None } else { ground(10.) });
    f.close_gaps();
    for i in 0..f.cells.len() {
        let [x, y] = f.at(i);
        let want = if single(x, y) { Some(NOTHING) } else if block(x, y) { None } else { Some(0) };
        assert_eq!(f.cells[i].map(|c| c.flags), want, "{x} {y}");
    }
    assert_eq!(at_door(&f, SMALL, [0., 0.], 0.), Err(Refusal::NoGround));
    assert_eq!(at_door(&f, SMALL, [44., 30.], 0.), Err(Refusal::Unmeasured));
    // 441 of 6561 samples are missing.
    assert!(f.unloaded());
    f.cells.fill(ground(10.));
    assert!(!f.unloaded());
}

#[test]
fn missing_ground_is_asked_for_again_square_by_square() {
    let f = field(|_, _| ground(10.));
    assert!(f.tiles(&vec![false; f.cells.len()]).is_empty());
    // Everything east of 30 m is missing, and there is sea west of it.
    let f = field(|x, _| match x {
        x if x > 30. => None,
        x if x > 20. => ground(0.).map(|c| Cell { flags: WATER, ..c }),
        _ => ground(10.),
    });
    let bed: Vec<bool> = f.cells.iter().map(|c| c.is_some_and(|c| c.flags & WATER == 0)).collect();
    let tiles = f.tiles(&bed);
    let mut asked: Vec<usize> = tiles.iter().flat_map(|(_, cells)| cells.clone()).collect();
    let all = asked.len();
    asked.sort_unstable();
    asked.dedup();
    assert_eq!(asked.len(), all);
    // Every gap, and the sea of the squares that have gaps. The squares begin
    // every 50 m from x = -80, so the sea from 22 to 30 m is in one with gaps
    // from 20 to 68 m.
    for i in 0..f.cells.len() {
        assert_eq!(asked.binary_search(&i).is_ok(), f.at(i)[0] > 20., "{:?}", f.at(i));
    }
    for (middle, cells) in &tiles {
        assert!(cells.iter().all(|&i| flat(f.at(i), *middle) <= 36.), "{middle:?}");
    }
}

#[test]
fn a_flat_roof_is_not_a_plot() {
    // 60 m square and 6 m up: level, dry, open and out of reach.
    let roof = field(|x, y| ground(if x.abs() <= 30. && (y - 45.).abs() <= 30. { 16. } else { 10. }));
    assert_eq!(at_door(&roof, SMALL, [0., 40.], 0.), Err(Refusal::CutOff));
    // The same height can be used once a road climbs to it.
    let ramp = field(|x, y| {
        let up = x.abs() <= 30. && (y - 45.).abs() <= 30.;
        ground(if up { 16. } else if x.abs() <= 4. && y > 0. { 10. + y * 0.4 } else { 10. })
    });
    assert!(at_door(&ramp, SMALL, [0., 40.], 0.).is_ok());
}

#[test]
fn a_turned_house_covers_the_ground_it_was_turned_to() {
    // Water from 6 m east on. The house lies north of its door and is 18 m
    // wide, so it fits only with its back to the west.
    let shore = marked(WATER, |x, _| x >= 6.);
    assert_eq!(at_door(&shore, SMALL, [0., 0.], 0.), Err(Refusal::Water));
    let west = at_door(&shore, SMALL, [-8., 0.], 90.).unwrap();
    let garden = west.point(0., 20., 0.);
    assert!((garden[0] + 28.).abs() < 1e-3 && garden[1].abs() < 1e-3);
    assert_eq!(at_door(&shore, SMALL, [-8., 0.], 270.), Err(Refusal::Water));
    // Every sample is inside the turned rectangle, and none is left out.
    let f = field(|_, _| ground(10.));
    let area = Area([-9., 0.], [9., 20.]);
    for turn in 0..24 {
        let yaw = turn as f32 * 15.;
        let (s, c) = yaw.to_radians().sin_cos();
        let covered = f.covered([3., -5.], yaw, area).unwrap();
        for i in 0..f.cells.len() {
            let p = f.at(i);
            let d = [p[0] - 3., p[1] + 5.];
            let (u, v) = (c * d[0] + s * d[1], c * d[1] - s * d[0]);
            let depth = (u.abs() - 10.).max((v - 10.).abs() - 11.);
            if depth.abs() > 1e-3 {
                assert_eq!(covered.contains(&i), depth < 0., "yaw {yaw} sample {p:?}");
            }
        }
    }
}

#[test]
fn a_garage_needs_its_own_side() {
    let tree = marked(OBJECT, |x, y| x == 14. && y == 6.);
    assert_eq!(at_door(&tree, SMALL, [0., 0.], 0.).unwrap().garage, [true, false]);
    // Turned round, drawn left is east.
    assert_eq!(at_door(&tree, SMALL, [0., 14.], 180.).unwrap().garage, [false, true]);
}

#[test]
fn a_drive_that_climbs_too_fast_is_refused() {
    let bank = field(|_, y| ground(if y < -4. { 10. - (-4. - y) * 0.45 } else { 10. }));
    assert_eq!(at_door(&bank, SMALL, [0., 0.], 0.), Err(Refusal::Yard));
}

const SEA: f32 = 0.3;

/// A beach whose ground, and the sea bed with it, is as high as `bed` says.
fn beach(bed: impl Fn(f32, f32) -> f32) -> Field {
    let mut f = field(|x, y| {
        let z = bed(x, y);
        let flags = if z >= SEA { 0 } else if SEA - z > WADE { WATER | DEEP } else { WATER };
        Some(Cell { z, above: HEADROOM, flags })
    });
    f.sea = Some(SEA);
    f
}

fn on_beach(f: &Field, door: [f32; 2]) -> Result<Fit, Refusal> {
    judge(f, &f.reached([0., 0., 1.]), SMALL, door, 0.)
}

#[test]
fn a_house_stands_in_shallow_water_and_not_in_deep() {
    // Sand 1 m high up to y = 6, then down a fifth to the given bed.
    let slope = |bed: f32| beach(move |_, y| (1. - 0.2 * (y - 6.).max(0.)).max(bed));
    let fit = on_beach(&slope(-0.8), [0., 0.]).unwrap();
    assert!((fit.low + 0.8).abs() < 1e-4 && (fit.base_z() - fit.low).abs() < 1e-6);
    assert!((fit.door[2] - 1.2).abs() < 1e-4 && (fit.drop() - 2.).abs() < 1e-4);
    assert_eq!(on_beach(&slope(-1.), [0., 0.]), Err(Refusal::Water));
    // Without a measured level no depth is known.
    let unknown = Field { sea: None, ..slope(-0.8) };
    assert_eq!(on_beach(&unknown, [0., 0.]), Err(Refusal::Water));
    // Water whose bed did not answer has the height of its surface.
    let mut no_bed = slope(-0.8);
    let i = no_bed.nearest([0., 16.]).unwrap();
    no_bed.cells[i] = Some(Cell { z: SEA, above: HEADROOM, flags: WATER | DEEP });
    assert_eq!(on_beach(&no_bed, [0., 0.]), Err(Refusal::Water));
}

#[test]
fn the_floor_stays_above_the_waves_on_low_sand() {
    let fit = on_beach(&beach(|_, _| 0.5), [0., 0.]).unwrap();
    assert!((fit.door[2] - (SEA + FREEBOARD)).abs() < 1e-4, "{fit:?}");
    let fit = on_beach(&beach(|_, _| 1.5), [0., 0.]).unwrap();
    assert!((fit.door[2] - 1.7).abs() < 1e-4, "{fit:?}");
}

#[test]
fn the_entrance_stays_on_dry_sand() {
    // Shallow water from `edge` towards the street.
    let front = |edge: f32| beach(move |_, y| if y < edge { 0.1 } else { 1. });
    assert_eq!(on_beach(&front(-2.), [0., 0.]), Err(Refusal::Water));
    assert_eq!(on_beach(&front(-10.), [0., 0.]), Err(Refusal::Water));
    assert_eq!(on_beach(&front(-14.), [0., 0.]).unwrap().garage, [true, true]);
    // Nobody drives to an island, so only the way in has to be dry.
    let island = |edge: f32| Field { island: true, ..front(edge) };
    assert_eq!(on_beach(&island(-10.), [0., 0.]).unwrap().garage, [false, false]);
    assert_eq!(on_beach(&island(-6.), [0., 0.]), Err(Refusal::Water));
    // Sand that was dry when it was measured and lies under the highest wave.
    let wave = beach(|_, y| if y < -2. { SEA + 0.03 } else { 1. });
    assert_eq!(on_beach(&wave, [0., 0.]), Err(Refusal::Water));
}

#[test]
fn shallow_water_can_be_waded_to_the_next_island() {
    // 20 m wide, with banks that can be walked.
    let channel = |bed: f32| beach(move |x, _| (0.6 - 0.3 * (10. - (x - 30.).abs()).max(0.)).max(bed));
    assert!(on_beach(&channel(-0.8), [60., 0.]).is_ok());
    assert_eq!(on_beach(&channel(-1.), [60., 0.]), Err(Refusal::CutOff));
}

#[test]
fn the_level_of_the_sea_leaves_out_pools_and_counts_waves() {
    let sea = (0..600).map(|i| 0.15 + (i % 20) as f32 * 0.01);
    let pool = std::iter::repeat_n(3.4, 200);
    assert!((sea_level(sea.chain(pool.clone()).collect(), 10201).unwrap() - 0.34).abs() < 1e-5);
    // The pools of one garden are no sea.
    assert_eq!(sea_level(pool.collect(), 10201), None);
    assert_eq!(sea_level(Vec::new(), 0), None);
}

#[test]
fn branches_keep_clear_of_the_walls() {
    let hit = |x: f32, y: f32, above: u8| {
        let mut f = field(|_, _| ground(10.));
        let i = f.nearest([x, y]).unwrap();
        f.cells[i] = Some(Cell { z: 10., above, flags: 0 });
        at_door(&f, SMALL, [0., 0.], 0.).map(|fit| fit.garage)
    };
    // The wall stands at 9 m and the terrace ends at 20 m.
    assert_eq!(hit(12., 6., 5), Err(Refusal::Object));
    assert_eq!(hit(0., 22., 5), Err(Refusal::Object));
    assert_eq!(hit(14., 6., 5), Ok([true, false]));
    assert_eq!(hit(0., 24., 5), Ok([true, true]));
    // A bush may stand beside the house and not under it.
    assert_eq!(hit(12., 6., 1), Ok([true, false]));
    assert_eq!(hit(8., 6., 1), Err(Refusal::Object));
}

/// The same ground 4 km east. The origin lies next to the parking lot.
const AWAY: f32 = 4000.;
const FAR_START: Point = [AWAY, 0., 10.];
fn away(mut f: Field) -> Field {
    f.west += AWAY;
    f
}

/// A view that is best towards `heading`.
fn views(heading: f32) -> Vec<([f32; 2], View)> {
    let score = |i: usize| {
        let away = (i as f32 * 10. - heading + 540.).rem_euclid(360.) - 180.;
        1. - away.abs() / 180.
    };
    vec![([0., 0.], View(std::array::from_fn(score)))]
}

#[test]
fn the_search_finds_the_only_level_ground_and_turns_the_garden_to_the_view() {
    // Rough ground with one level square of 56 m to the north-east.
    let level = |x: f32, y: f32| (x - 40.).abs() <= 28. && (y - 40.).abs() <= 28.;
    let f = field(|x, y| {
        let rough = if ((x + y) / 2.) as i32 % 2 == 0 { 0. } else { 1.1 };
        ground(if level(x, y) { 10. } else { 10. + rough })
    });
    let rocks = field(|x, y| {
        let c = f.cells[f.nearest([x, y]).unwrap()].unwrap();
        Some(Cell { flags: if level(x, y) || (x + y) as i32 % 12 != 0 { 0 } else { OBJECT }, ..c })
    });
    let rocks = away(rocks);
    for heading in [0., 90., 180., 270.] {
        let fit = best(&rocks, FAR_START, &views(heading), SMALL).unwrap();
        assert!(level(fit.door[0] - AWAY, fit.door[1]), "{fit:?}");
        assert_eq!(fit.yaw, heading, "{fit:?}");
        assert!((fit.drop() - 0.2).abs() < 1e-3);
        assert_eq!(best(&rocks, FAR_START, &views(heading), SMALL), Ok(fit));
    }
}

#[test]
fn a_search_without_a_place_gives_the_commonest_reason() {
    let slope = away(field(|_, y| ground(10. + 0.2 * y)));
    match best(&slope, FAR_START, &[], FOOTPRINTS[2]) {
        Err(Refusal::Steep(drop)) => assert!(drop > STEP_LIMIT && drop < 7.1, "{drop}"),
        other => panic!("{other:?}"),
    }
    assert_eq!(best(&away(field(|_, _| None)), FAR_START, &[], SMALL), Err(Refusal::CutOff));
    // Most ways to stand on the small dry part reach past the survey.
    let corner = away(marked(WATER, |x, y| x > -50. || y > -50.));
    assert_eq!(best(&corner, [AWAY - 60., -60., 10.], &[], FOOTPRINTS[1]), Err(Refusal::Water));
    let streets = away(marked(ROAD, |x, y| x as i32 % 16 == 0 || y as i32 % 16 == 0));
    assert_eq!(best(&streets, FAR_START, &[], SMALL), Err(Refusal::Road));
}

#[test]
fn the_search_keeps_clear_of_the_mods_own_places() {
    let pad = KEEPS[3].at;
    let mut f = Field::around(pad, 80.);
    f.cells.fill(ground(108.));
    let start = [pad[0], pad[1], 108.];
    let fit = best(&f, start, &[], SMALL).unwrap();
    let centre = fit.point(0., SMALL.depth * 0.5, 0.);
    assert!(flat([centre[0], centre[1]], pad) >= 78.);
    // The house at Panda Key shows its objects for 275 m around it.
    let key = KEEPS[2].at;
    assert_eq!(clash([key[0] + 600., key[1]]).map(|c| (c.0, c.2)), Some(("the Panda Key house", 625.)));
    assert_eq!(clash([key[0] + 626., key[1]]), None);
    assert_eq!(clash(pad), None);
    // Of the islands of West Key the eastern one is too near.
    let mut f = Field::around([key[0] - 590., key[1]], 80.);
    f.cells.fill(ground(1.));
    let fit = best(&f, [key[0] - 590., key[1], 1.], &[], SMALL).unwrap();
    assert!(flat([fit.door[0], fit.door[1]], key) >= 625., "{fit:?}");
}

#[test]
fn the_airfield_strip_stays_clear() {
    // The three houses of the first survey stood across it.
    for (size, door) in [(SMALL, [-4137., 5548.3]), (FOOTPRINTS[1], [-4129., 5548.3]), (FOOTPRINTS[2], [-4329., 5551.])] {
        let mut f = Field::around(door, 80.);
        f.cells.fill(ground(108.));
        let reached = f.reached([door[0], door[1], 108.]);
        assert_eq!(judge(&f, &reached, size, door, 270.), Err(Refusal::Near(STRIP_NAME)));
    }
    let [x, y, _] = [-4220.5, 5564., 108.15];
    assert!(on_strip([x, y]) && on_strip([-4140., 5537.]));
    assert!(!on_strip([x, 5573.]) && !on_strip([x, 5527.]) && !on_strip([-4424., 5550.]));
    // The door faces the strip from the north, with its yard beside it.
    let mut f = Field::around([x, 5590.], 80.);
    f.cells.fill(ground(108.));
    let reached = f.reached([x, 5590., 108.]);
    assert!(judge(&f, &reached, SMALL, [x, 5586.], 0.).is_ok());
    assert_eq!(judge(&f, &reached, SMALL, [x, 5582.], 0.), Err(Refusal::Near(STRIP_NAME)));
}

#[test]
fn views_weigh_sight_water_and_height() {
    assert_eq!(View::score(200., 1., 20.), 1.);
    assert_eq!(View::score(0., 0., -5.), 0.);
    assert!(View::score(200., 0.9, 0.) > View::score(200., 0., 5.));
    let v = views(90.)[0].1;
    assert!(v.towards(90.) > v.towards(60.) && v.towards(60.) > v.towards(270.));
    assert!((v.towards(0.) - v.towards(180.)).abs() < 1e-5);
}

fn record() -> Record {
    let mut f = field(|x, y| {
        let flags = if x > 60. { WATER } else if y < -70. { ROAD | OBJECT } else { 0 };
        (x != 2.).then_some(Cell { z: (1000. + (y * 1.5).round()) / 100., above: if y > 76. { 7 } else { HEADROOM }, flags })
    });
    f.cells[0] = Some(Cell { z: -1.25, above: 0, flags: INDOORS });
    f.cells[1] = Some(Cell { z: 0., above: 0, flags: NOTHING });
    let fit = Fit {
        size: FOOTPRINTS[1],
        door: [-30.5, 4., 10.25],
        yaw: 285.,
        street_z: 9.98,
        low: 9.75,
        high: 10.05,
        garage: [false, true],
        view: 0.625,
        score: 1.125,
    };
    Record {
        id: "shore".into(),
        at: [0., 0., 10.5],
        field: f,
        things: Vec::new(),
        views: views(90.).into_iter().map(|(p, v)| (p, View(v.0.map(|x| (x * 1000.).round() / 1000.)))).collect(),
        road: Some([12.5, -40.25, 9.5]),
        fits: [
            Ok(Fit { size: SMALL, garage: [true, true], ..fit }),
            Ok(fit),
            Err(Refusal::Steep(3.14).to_string()),
        ],
        wanted: (0, 64),
    }
}

#[test]
fn a_record_reads_back_as_it_was_written() {
    let r = record();
    let text = r.write();
    assert_eq!(Record::read(&text), Ok(vec![r.clone()]));
    let [x, y, z] = r.at;
    assert!(text.starts_with(&format!("place shore {x} {y} {z}\ngrid shore -80 -80 81 81\nrow shore -125ia0 ")));
}

#[test]
fn a_record_keeps_the_level_of_the_sea() {
    let mut r = record();
    r.field.sea = Some(0.34);
    assert_eq!(Record::read(&r.write()), Ok(vec![r.clone()]));
    (r.road, r.field.island) = (None, true);
    assert_eq!(Record::read(&r.write()), Ok(vec![r]));
}

#[test]
fn a_record_keeps_what_the_rays_met() {
    let tree = Thing { model: 0x254d_e5ef_0cd2_f8bb, at: [-12.5, 40.2, 9.8], cells: vec![7, 8, 88] };
    let r = Record { things: vec![tree.clone(), Thing { model: 0x1a, at: [0., 1.5, -2.], cells: vec![90] }], ..record() };
    assert!(r.write().contains("\nthing shore 254de5ef0cd2f8bb -12.5 40.2 9.8 7,8,88\nthing shore 000000000000001a "));
    assert_eq!(Record::read(&r.write()), Ok(vec![r]));
}

#[test]
fn an_interrupted_survey_keeps_the_places_it_finished() {
    let r = record();
    let whole = r.write();
    let mut other = r.clone();
    other.id = "hill".into();
    let cut = other.write();
    // The last line can end anywhere, also inside a number.
    let text = format!("{whole}{}", &cut[..cut.len() * 2 / 3]);
    assert_eq!(Record::read(&text), Ok(vec![r.clone()]));
    let again = Record { wanted: (2, 61), ..r.clone() };
    assert_eq!(Record::read(&format!("{whole}{}", again.write())), Ok(vec![again]));
    assert_eq!(Record::read("place hill 1 2 3\nend hill no ground\n"), Ok(vec![]));
    assert!(Record::read("place hill 1 2\n").is_err());
    assert!(Record::read(&whole.replacen("row shore ", "row shore 5 ", 1)).is_err());
}

#[test]
fn a_place_that_never_loaded_is_not_finished() {
    let none = std::array::from_fn(|_| Err(Refusal::Unmeasured.to_string()));
    let lost = Record { field: field(|x, _| if x > 40. { None } else { ground(10.) }), fits: none, ..record() };
    assert!(lost.write().ends_with("\nend shore not loaded\n"));
    assert_eq!(Record::read(&lost.write()), Ok(vec![]));
    // What fits on the part that was loaded still counts.
    let half = Record { fits: record().fits, ..lost };
    assert!(half.write().ends_with("\nend shore ok\n"));
}

#[test]
fn the_candidate_list_is_checked() {
    let good = "# id | name | price | x y z | evidence\n\nhill | Hill | 500 | 1 -2.5 3 | run 9\n";
    let list = candidates(good).unwrap();
    assert_eq!((list[0].id.as_str(), list[0].price, list[0].at), ("hill", 500, [1., -2.5, 3.]));
    for bad in [
        "hill | Hill | 500 | 1 2 3",
        "Hill | Hill | 500 | 1 2 3 | run 9",
        "hill | Hill | 5.5 | 1 2 3 | run 9",
        "hill | Hill | 500 | 1 2 | run 9",
        "hill | Hill | 500 | 1 2 NaN | run 9",
        "hill | Hill | 500 | 1 2 3 |",
        "hill | Hill | 5 | 1 2 3 | run 9\nhill | Hill | 5 | 1 2 3 | run 9",
    ] {
        assert!(candidates(bad).is_err(), "{bad}");
    }
}

/// A house of `w` by `d` metres with its door in the middle. The garage has
/// three bays and stands as the desk puts it, on the side of the sign.
fn drawing(w: f32, d: f32, garage: Option<f32>) -> Shape {
    let half = w * 0.5;
    let beside = |near: f32, far: f32, from: f32, to: f32, side: f32| {
        let (a, b) = (side * near, side * far);
        Area([a.min(b), from], [a.max(b), to])
    };
    let front = d * 0.5 + 1.5 - 11.;
    Shape {
        house: Area([-half, 0.], [half, d]),
        entrance: 0.,
        garage: garage.map(|side| Annex {
            floor: beside(half, half + 12., front, front + 11., side),
            drive: beside(half, half + 12., front - 8., front, side),
            path: None,
        }),
    }
}

/// Everything on or beside the drawing that a sample says is wrong. It reads
/// the survey by itself and shares nothing with the search but the frame.
fn faults(r: &Record, clears: &[u64], shape: &Shape, s: &Stance) -> Vec<String> {
    let (sin, cos) = s.yaw.to_radians().sin_cos();
    let hidden = |i: usize| {
        let mut on = r.things.iter().filter(|t| t.cells.contains(&i)).peekable();
        on.peek().is_some()
            && on.all(|t| s.hide.iter().any(|p| p.model == t.model && (0..3).all(|k| (p.at[k] - t.at[k]).abs() < 0.15)))
    };
    assert!(s.hide.iter().all(|p| clears.contains(&p.model)));
    let mut out = Vec::new();
    for (i, cell) in r.field.cells.iter().enumerate() {
        let p = r.field.at(i);
        let d = [p[0] - s.door[0], p[1] - s.door[1]];
        let (u, v) = (cos * d[0] + sin * d[1], cos * d[1] - sin * d[0]);
        let on = |a: Area, by: f32| u >= a.0[0] - by && u <= a.1[0] + by && v >= a.0[1] - by && v <= a.1[1] + by;
        let house = on(shape.house, 0.9) || on(Area([shape.house.0[0], shape.house.0[1] - 2.9], [shape.house.1[0], shape.house.1[1] + 2.9]), 0.);
        let steps = on(Area([shape.entrance - 2., -5.5], [shape.entrance + 2., 0.]), 0.);
        let [garage, drive] = shape.garage.map_or([false; 2], |g| [on(g.floor, 0.9) || g.path.is_some_and(|p| on(p, 0.)), on(g.drive, 0.)]);
        if !(house || steps || garage || drive) {
            continue;
        }
        let Some(c) = cell else {
            out.push(format!("not surveyed at {u:.1} {v:.1}"));
            continue;
        };
        let wet = c.flags & WATER != 0 || r.field.sea.is_some_and(|w| c.z < w);
        let object = c.above < HEADROOM || c.flags & OBJECT != 0;
        for (bad, what) in [
            (object && !hidden(i), "blocked"),
            (c.flags & (INDOORS | NOTHING | DEEP | ROAD) != 0, "no ground"),
            (wet && !house, "wet"),
            (c.z > s.door[2] - LIFT + 0.01 && !drive, "over the floor"),
            (c.z > s.door[2] && drive, "drive over the floor"),
            (c.z < s.door[2] - STEP_LIMIT - 0.01, "too deep"),
        ] {
            if bad {
                out.push(format!("{what} at {u:.1} {v:.1}"));
            }
        }
    }
    out
}

/// Why the player could not walk from the arrival point to the entrance steps
/// and see the door on the way. It reads the survey by itself, as `faults`.
pub(in super::super) fn way_in(p: &Plot, shape: &Shape, s: &Stance) -> Result<(), String> {
    let r = p.record().unwrap();
    let (sin, cos) = s.yaw.to_radians().sin_cos();
    let frame = |[x, y]: [f32; 2]| {
        let d = [x - s.door[0], y - s.door[1]];
        [cos * d[0] + sin * d[1], cos * d[1] - sin * d[0]]
    };
    let on = |Area(a, b): Area, by: [f32; 2], [u, v]: [f32; 2]| {
        u >= a[0] - by[0] && u <= b[0] + by[0] && v >= a[1] - by[1] && v <= b[1] + by[1]
    };
    // Lower than a player's head and a bit. Some crowns of Watson Bay hang
    // 11 m over the ground, and a player walks and looks under them.
    let low = |c: &Cell| c.above < 3 || c.flags & OBJECT != 0;
    let mut grows = r.field.cells.iter().map(|c| c.as_ref().is_some_and(low)).collect::<Vec<_>>();
    let mut stands = grows.clone();
    for t in &r.things {
        t.cells.iter().for_each(|&i| grows[i] = true);
    }
    for (i, stands) in stands.iter_mut().enumerate().filter(|s| *s.1) {
        let mut on = r.things.iter().filter(|t| t.cells.contains(&i)).peekable();
        let gone = |t: &Thing| s.hide.iter().any(|p| p.model == t.model && (0..3).all(|k| (p.at[k] - t.at[k]).abs() < 0.15));
        *stands = on.peek().is_none() || !on.all(gone);
    }
    let depth = |i: usize| {
        let c = r.field.cells[i].unwrap();
        let sea = r.field.sea.unwrap_or(if c.flags & WATER != 0 { f32::MAX } else { f32::MIN });
        sea - c.z
    };
    let start = r.field.nearest([s.arrive[0], s.arrive[1]]).unwrap();
    if grows[start] || depth(start) > 0. {
        return Err(format!("arrives on no open dry ground: {:?}", r.field.cells[start]));
    }
    let front = shape.house.0[1];
    let steps = Area([shape.entrance - 2., front - 6.5], [shape.entrance + 2., front - 2.9]);
    let mut seen = vec![false; r.field.cells.len()];
    let mut next = vec![start];
    let mut there = false;
    while let Some(i) = next.pop() {
        if std::mem::replace(&mut seen[i], true) {
            continue;
        }
        let at = frame(r.field.at(i));
        there |= on(steps, [0., 0.], at);
        let [w, h] = [r.field.columns, r.field.rows];
        let (u, v) = (i % w, i / w);
        let sides = [(u > 0, i.wrapping_sub(1)), (u + 1 < w, i + 1), (v > 0, i.wrapping_sub(w)), (v + 1 < h, i + w)];
        for n in sides.into_iter().filter(|n| n.0).map(|n| n.1) {
            let Some(c) = r.field.cells[n] else { continue };
            let p = frame(r.field.at(n));
            let built = on(shape.house, [0.9, 2.9], p) || shape.garage.is_some_and(|g| on(g.floor, [0.9, 1.2], p));
            let barred = c.flags & (INDOORS | NOTHING | ROAD) != 0;
            let rise = (c.z - r.field.cells[i].unwrap().z).abs();
            if !built && !barred && !stands[n] && depth(n) <= 0.2 && rise <= WALK_RISE {
                next.push(n);
            }
        }
    }
    if !there {
        return Err(format!("no dry way from {:?} to the steps", s.arrive));
    }
    let [a, b] = [frame([s.arrive[0], s.arrive[1]]), [shape.entrance, front]];
    let far = flat(a, b);
    for n in 0..(far * 2.) as usize {
        let f = n as f32 * 0.5 / far;
        let [u, v] = [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f];
        if v > front - 2.9 {
            break;
        }
        let i = r.field.nearest([s.door[0] + cos * u - sin * v, s.door[1] + sin * u + cos * v]).unwrap();
        if stands[i] || shape.garage.is_some_and(|g| on(g.floor, [0., 0.], [u, v])) {
            return Err(format!("does not see the door past {u:.1} {v:.1}"));
        }
    }
    Ok(())
}

/// Share of water between 5 and 60 m behind the garden wall, 40 degrees to
/// each side.
fn water_behind(r: &Record, shape: &Shape, s: &Stance) -> f32 {
    let (sin, cos) = s.yaw.to_radians().sin_cos();
    let (mut wet, mut all) = (0., 0.);
    for (i, cell) in r.field.cells.iter().enumerate() {
        let p = r.field.at(i);
        let d = [p[0] - s.door[0], p[1] - s.door[1]];
        let (u, v) = (cos * d[0] + sin * d[1], cos * d[1] - sin * d[0] - shape.house.1[1]);
        let mid = (shape.house.0[0] + shape.house.1[0]) * 0.5;
        if v > 0. && (5. ..60.).contains(&(u - mid).hypot(v)) && (u - mid).abs() <= v * 40f32.to_radians().tan() {
            all += 1.;
            wet += f32::from(u8::from(cell.is_some_and(|c| c.flags & WATER != 0)));
        }
    }
    wet / f32::max(all, 1.)
}

fn surveyed(f: Field) -> Record {
    Record { field: f, things: Vec::new(), views: views(0.), road: Some([0., -70., 10.]), at: START, ..record() }
}

fn far_off(r: Record) -> Record {
    Record { field: away(r.field), at: FAR_START, views: r.views.into_iter().map(|(p, v)| ([p[0] + AWAY, p[1]], v)).collect(), ..r }
}

#[test]
fn a_drawing_goes_where_its_own_garage_fits() {
    // A wall of rocks from north to south. A house beside it needs the side
    // of its garage free, so the two drawings go to different ground.
    let r = far_off(surveyed(marked(OBJECT, |x, _| x.abs() < 3.)));
    let ground = Ground::new(r.clone(), &[]);
    for side in [-1., 1.] {
        let shape = drawing(28., 18., Some(side));
        let s = ground.best(&shape).unwrap();
        assert_eq!(faults(&r, &[], &shape, &s), Vec::<String>::new(), "{s:?}");
        assert_eq!(s.yaw, 0., "the garden faces the view");
        assert_eq!(ground.best(&shape).unwrap(), s, "the same place every time");
    }
}

#[test]
fn a_house_stays_dry_when_there_is_dry_ground() {
    // Sand up to 40 m wide between two bays. A small house has room on it.
    let mut r = surveyed(beach(|x, _| if x.abs() < 20. { 1. } else { -0.4 }));
    (r.at, r.road) = ([0., 0., 1.], None);
    r.field.island = true;
    let r = far_off(Record { at: [0., 0., 1.], ..r });
    let r = Record { at: [AWAY, 0., 1.], ..r };
    let ground = Ground::new(r.clone(), &[]);
    let small = drawing(18., 14., None);
    let s = ground.best(&small).unwrap();
    assert!(s.wet == 0. && s.door[2] >= SEA + FREEBOARD, "{s:?}");
    assert_eq!(faults(&r, &[], &small, &s), Vec::<String>::new());
    // A longer one than the sand is wide reaches over the shallow water.
    let long = drawing(44., 14., None);
    let s = ground.best(&long).unwrap();
    assert_eq!(faults(&r, &[], &long, &s), Vec::<String>::new());
}

#[test]
fn only_plants_make_room_and_only_where_the_house_stands() {
    // Palms 12 m apart leave no room for a house between them.
    let grid = |v: f32| (v as i32).rem_euclid(12) == 0;
    let mut r = surveyed(field(|x, y| {
        ground(10.).map(|c| if grid(x) && grid(y) { Cell { above: 6, flags: OBJECT, ..c } } else { c })
    }));
    let palm = |i: usize| Thing { model: 0x51, at: { let [x, y] = r.field.at(i); [x, y, 10.] }, cells: vec![i] };
    r.things = (0..r.field.cells.len()).filter(|&i| r.field.cells[i].unwrap().above < HEADROOM).map(palm).collect();
    for t in &mut r.things {
        t.at[0] += AWAY;
    }
    let r = far_off(r);
    let shape = drawing(18., 14., None);
    assert_eq!(Ground::new(r.clone(), &[]).best(&shape), Err(Refusal::Object));
    let s = Ground::new(r.clone(), &[0x51]).best(&shape).unwrap();
    assert_eq!(faults(&r, &[0x51], &shape, &s), Vec::<String>::new());
    // About 24 by 25 m with the free border around it.
    assert!((4..=9).contains(&s.hide.len()), "{}", s.hide.len());
    // Every one of them is hidden, and none that grows clear of the house.
    let stone = find::stone(&shape);
    let clear = clearing(&[0x51], stone, &s);
    for t in &r.things {
        let gone = clear.iter().any(|h| h.covers(t.model, t.at));
        let on = s.hide.iter().any(|p| p.at == t.at);
        let far = flat([t.at[0], t.at[1]], [s.door[0], s.door[1]]) > 30.;
        assert!(gone || !on, "{t:?}");
        assert!(!gone || !far, "{t:?}");
    }
    // A plant of another model stays, and so does the ground around it closed.
    assert_eq!(Ground::new(r, &[0x52]).best(&shape), Err(Refusal::Object));
}

#[test]
fn every_plot_takes_drawings_with_the_garage_on_either_side() {
    for p in PLOTS {
        let r = p.record().unwrap();
        for [w, d] in [[18., 14.], [28., 18.], [36., 24.]] {
            for side in [None, Some(-1.), Some(1.)] {
                let shape = drawing(w, d, side);
                let placed = p.stand(&shape).unwrap_or_else(|e| panic!("{} {w}x{d} {side:?}: {e}", p.id));
                let s = &placed.stance;
                let built = Shape { garage: shape.garage.filter(|_| placed.garage), ..shape };
                assert_eq!(placed.garage, r.road.is_some(), "{}", p.id);
                assert_eq!(faults(&r, p.clears, &built, s), Vec::<String>::new(), "{} {w}x{d} {side:?} {s:?}", p.id);
                assert!(water_behind(&r, &shape, s) > 0.2, "{} {w}x{d} {side:?} {s:?}", p.id);
                assert!(w > 30. || s.wet == 0., "{} {w}x{d} {side:?} {s:?}", p.id);
                // As many hides as stood at once on Panda Key.
                assert!(placed.clear.len() <= 108, "{} {w}x{d}: {}", p.id, placed.clear.len());
                // Near enough for the house to be made, and off its steps.
                let away = flat([s.arrive[0], s.arrive[1]], [s.door[0], s.door[1]]);
                assert!((9. ..60.).contains(&away), "{} arrives {away:.0} m away", p.id);
                assert_eq!(way_in(p, &built, s), Ok(()), "{} {w}x{d} {side:?} {s:?}", p.id);
            }
        }
    }
}

#[test]
fn a_plot_says_what_does_not_fit() {
    let watson = PLOTS.iter().find(|p| p.id == "watson").unwrap();
    let why = |s: Shape| watson.stand(&s).unwrap_err();
    assert_eq!(why(drawing(80., 80., Some(1.))), Refusal::TooLarge);
    let small = drawing(18., 14., Some(1.));
    let long = Annex { drive: Area([9., -170.], [21., -5.]), ..small.garage.unwrap() };
    assert_eq!(why(Shape { garage: Some(long), ..small }), Refusal::NoGarage);
    assert_eq!(Refusal::TooLarge.to_string(), "The house is too large for this plot. Draw a smaller one.");
    assert_eq!(Refusal::NoGarage.to_string(), "The garage does not fit on this plot. Draw fewer bays or change its side.");
}

#[test]
fn plots_have_names_prices_and_room_between_them() {
    for (i, p) in PLOTS.iter().enumerate() {
        assert!(crate::shopconfig::money(p.price) > 0 && !p.name.is_empty() && !p.evidence.is_empty(), "{}", p.id);
        let r = p.record().unwrap();
        // More plants than a house can count would stay in its way.
        assert!(r.things.iter().filter(|t| p.clears.contains(&t.model)).count() <= 256, "{}", p.id);
        // Two finished houses may not stand at the same time. A house can
        // reach 100 m from the middle of its survey.
        for q in &PLOTS[..i] {
            let [a, b] = [r.at, q.record().unwrap().at].map(|a| [a[0], a[1]]);
            assert!(q.id != p.id && flat(a, b) >= HOUSE_BUILT + HOUSE_SHOWN + 200., "{} and {}", p.id, q.id);
        }
    }
}

/// Prints where drawings of many sizes would stand on every plot.
#[test]
#[ignore = "prints a table"]
fn table_of_places() {
    for p in PLOTS {
        let r = p.record().unwrap();
        for [w, d] in [[14., 10.], [18., 14.], [22., 16.], [28., 18.], [30., 18.], [34., 20.], [36., 24.]] {
            for side in [None, Some(-1.), Some(1.)] {
                let shape = drawing(w, d, side);
                let begun = std::time::Instant::now();
                let ground = Ground::new(p.record().unwrap(), p.clears);
                let what = match ground.best(&shape) {
                    Ok(s) => format!(
                        "door {:.1} {:.1} {:.2} yaw {} steps {:.2} base {:.2} view {:.2} water {:.2} wet {:.2} hide {} arrive {:.0} m",
                        s.door[0], s.door[1], s.door[2], s.yaw, s.door[2] - s.street, s.door[2] - s.ground, s.view,
                        water_behind(&r, &shape, &s), s.wet, s.hide.len(),
                        flat([s.arrive[0], s.arrive[1]], [s.door[0], s.door[1]])
                    ),
                    Err(e) => e.to_string(),
                };
                println!("{} {w}x{d} garage {side:?}: {what} ({} ms)", p.id, begun.elapsed().as_millis());
            }
        }
    }
}

/// Reads the results named by LARP_PLOT_RESULTS and searches the recorded
/// ground again, for a change of the rules without another run. LARP_PLOT_AT
/// (x y z) is another place to start from, LARP_PLOT_CLEAR the models to take
/// away first, in hexadecimal digits with commas between them.
#[test]
#[ignore = "needs the results of a survey"]
fn search_recorded_ground_again() {
    let text = std::fs::read_to_string(std::env::var("LARP_PLOT_RESULTS").unwrap()).unwrap();
    for mut r in Record::read(&text).unwrap() {
        // The first survey marked open ground near an interior as indoors.
        for c in r.field.cells.iter_mut().flatten().filter(|c| c.above == HEADROOM) {
            c.flags &= !INDOORS;
        }
        // In results without a level the sea covered at least the highest bed
        // that was wet. It lies at 0 m, and pools with a bed over 0.5 m do not
        // count.
        let beds = r.field.cells.iter().flatten().filter(|c| c.flags & WATER != 0 && c.z < 0.5).map(|c| c.z);
        let level = beds.clone().fold(f32::MIN, f32::max) + 0.05;
        r.field.sea = r.field.sea.or_else(|| sea_level(vec![level; beds.count()], r.field.cells.len()));
        r.field.island = r.field.sea.is_some() && r.road.is_none();
        let start = std::env::var("LARP_PLOT_AT").ok().and_then(|t| numbers(&t)).unwrap_or(r.at);
        println!("{} sea {:?} island {} start {start:?}", r.id, r.field.sea, r.field.island);
        let clear = std::env::var("LARP_PLOT_CLEAR").unwrap_or_default();
        let gone = |t: &&Thing| clear.split(',').any(|m| u64::from_str_radix(m, 16) == Ok(t.model));
        for &i in r.things.iter().filter(gone).flat_map(|t| &t.cells) {
            if let Some(c) = &mut r.field.cells[i] {
                (c.above, c.flags) = (HEADROOM, c.flags & !OBJECT);
            }
        }
        let missing = |f: &Field| f.cells.iter().filter(|c| c.is_none()).count();
        let before = missing(&r.field);
        r.field.close_gaps();
        println!("{} missing {before}, without ground {}", r.id, before - missing(&r.field));
        for (i, size) in FOOTPRINTS.into_iter().enumerate() {
            let now = best(&r.field, start, &r.views, size).map_err(|why| why.to_string());
            println!("{} {:.0}x{:.0}\n  then {:?}\n  now  {now:?}", r.id, size.width, size.depth, r.fits[i]);
        }
    }
}

/// Where a house needs the fewest plants hidden, from the results named by
/// LARP_PLOT_RESULTS. Everything the rays met is taken away first, and what
/// stood in the places that then remain is counted. LARP_PLOT_NEAR is how far
/// a house stays from Panda Key, 625 m when it is left out. LARP_PLOT_WITHIN
/// is `x y metres` and keeps the doors around that point.
///
/// The survey looks at a place again from close by and may find more.
#[test]
#[ignore = "needs the results of a survey"]
fn fewest_plants_to_hide() {
    let text = std::fs::read_to_string(std::env::var("LARP_PLOT_RESULTS").unwrap()).unwrap();
    let apart: f32 = std::env::var("LARP_PLOT_NEAR").map_or(HOUSE_BUILT + HOUSE_SHOWN, |t| t.parse().unwrap());
    let within = std::env::var("LARP_PLOT_WITHIN").ok().and_then(|t| numbers::<3>(&t));
    for r in Record::read(&text).unwrap().into_iter().filter(|r| !r.things.is_empty()) {
        let mut bare = r.field.clone();
        let mut stood = vec![Vec::new(); bare.cells.len()];
        for (n, t) in r.things.iter().enumerate() {
            for &i in &t.cells {
                stood[i].push(n);
                if let Some(c) = &mut bare.cells[i] {
                    (c.above, c.flags) = (HEADROOM, c.flags & !OBJECT);
                }
            }
        }
        let reached = bare.reached(r.at);
        for size in FOOTPRINTS {
            let half = size.width * 0.5;
            let ground = Area([-half, -YARD], [half, size.depth + TERRACE]);
            // As in `judge`, where only what is over head height counts here.
            let crown = Area(
                [-half - CROWN + GROW, -CROWN + GROW],
                [half + CROWN - GROW, size.depth + TERRACE + CROWN - GROW],
            );
            let branch = |i: &usize| r.field.cells[*i].is_some_and(|c| (BRANCH..HEADROOM).contains(&c.above));
            let mut found: Vec<(usize, Fit, Vec<usize>)> = Vec::new();
            let mut why = std::collections::BTreeMap::<String, usize>::new();
            for index in 0..bare.cells.len() {
                let door = bare.at(index);
                let away = within.is_some_and(|[x, y, far]| flat(door, [x, y]) > far);
                if away || !reached[index] || bare.cells[index].is_none_or(|c| c.blocked().is_some()) {
                    continue;
                }
                if flat(door, KEEPS[2].at) < apart {
                    *why.entry("near Panda Key".into()).or_default() += 24;
                    continue;
                }
                for turn in 0..24 {
                    let yaw = turn as f32 * 15.;
                    let mut fit = match judge(&bare, &reached, size, door, yaw) {
                        Ok(fit) => fit,
                        Err(e) => {
                            *why.entry(e.to_string()).or_default() += 1;
                            continue;
                        }
                    };
                    let over = bare.covered(door, yaw, crown).unwrap_or_default().into_iter().filter(branch);
                    let under = bare.covered(door, yaw, ground).unwrap_or_default();
                    let mut plants: Vec<usize> =
                        over.chain(under).flat_map(|i| stood[i].iter().copied()).collect();
                    plants.sort_unstable();
                    plants.dedup();
                    fit.view = view_at(&r.views, door).map_or(0., |v| v.towards(yaw));
                    found.push((plants.len(), fit, plants));
                }
            }
            found.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.view.total_cmp(&a.1.view)));
            println!("{} {:.0}x{:.0}: {} places, refused {why:?}", r.id, size.width, size.depth, found.len());
            for (n, fit, plants) in found.iter().take(3) {
                let [x, y, z] = fit.door;
                println!("  {n} plants: door {x:.2} {y:.2} {z:.2} yaw {} drop {:.2} view {:.2} garage {:?}", fit.yaw, fit.drop(), fit.view, fit.garage);
                for &p in plants {
                    let t = &r.things[p];
                    println!("    {:016x} {:.1} {:.1} {:.1} over {} samples", t.model, t.at[0], t.at[1], t.at[2], t.cells.len());
                }
            }
        }
    }
}
