use super::super::super::grass;
use super::super::house::{self, Choices, House, tests::GAME, tests::control};
use super::super::property::drawings;
use super::super::{Check, MAX_CLOSED, budget::Want, facade, furnish::Piece, world};
use super::*;

fn plot(id: &str) -> &'static Plot {
    PLOTS.iter().find(|p| p.id == id).unwrap()
}

fn mirrored(plans: &[Plan]) -> Vec<Plan> {
    plans.iter().map(|p| p.mirrored().unwrap()).collect()
}

#[test]
fn without_the_switch_the_house_stays_on_the_test_field() {
    let mut ground = Ground::default();
    assert_eq!(ground.site(), Some(Site::SURVEY));
    assert_eq!(ground.plans(control()), control());
    assert_eq!(chosen(&control()), Ok(None));
    let text = "goto LARP_SHOP_GOTO=1,2,3,0@w10|4,5,6,0@w76\n";
    assert_eq!(with_visit(text.into(), None), text);
    assert_eq!(
        lot("nowhere", &control()).unwrap_err(),
        "there is no plot nowhere"
    );
}

#[test]
fn a_garage_on_the_left_finds_its_own_place() {
    // Watson Bay once took the garage on the right only, because it had one
    // fixed place for each size of house.
    let [right, left] =
        [control(), mirrored(&control())].map(|plans| on(plot("watson"), &plans).unwrap());
    for (l, plans) in [(&right, control()), (&left, mirrored(&control()))] {
        assert!(l.garage);
        assert_eq!(l.plans, plans);
        assert!(l.site.drop() <= 2.05, "{:?}", l.site);
    }
    assert_ne!(right.site, left.site);
}

#[test]
fn a_plot_without_a_road_takes_the_house_without_its_garage() {
    let l = on(plot("westkey"), &control()).unwrap();
    assert!(!l.garage && !l.stance.hide.is_empty());
    for (bare, drawn) in l.plans.iter().zip(control()) {
        assert_eq!((bare.house, &bare.rooms), (drawn.house, &drawn.rooms));
        assert!(bare.garage.bays.is_empty() && bare.garage.path.is_none());
        let garage = [Entrance::HouseSide, Entrance::GarageSide, Entrance::Vehicle(0)];
        assert!(bare.doors.iter().all(|d| !garage.contains(&d.entrance)));
    }
}

/// Nothing of the house beside its roof, and every side closed.
fn stands_free(h: &House) -> Result<(), String> {
    let house = h.plans[0].house;
    for p in &h.shell.pieces {
        let Some((_, [a, b])) = facade::bounds(p) else {
            continue;
        };
        let out = (house.min[0] - a[0]).max(b[0] - house.max[0]);
        if out > 1.6 {
            return Err(format!("a piece {out:.2} m beside the house: {p:?}"));
        }
    }
    if h.shell.probes.iter().any(|p| {
        p.check == Check::Floor && p.level == 0 && {
            let [x, _] = p.at;
            x < house.min[0] - 0.01 || x > house.max[0] + 0.01
        }
    }) {
        return Err("a floor is looked for beside the house".into());
    }
    Ok(())
}

#[test]
fn a_house_without_its_garage_is_finished_on_all_sides() {
    // `resolve` refuses a house with a hole in its walls, floors or roof.
    let mut seen = 0;
    for d in drawings().into_iter().step_by(3) {
        let bare: Vec<_> = d.plans.iter().map(|p| p.without_garage().unwrap()).collect();
        let resolve = |plans| house::resolve(plans, Choices::default(), Site::SURVEY, GAME);
        match (resolve(&d.plans), resolve(&bare)) {
            (Ok(with), Ok(without)) => {
                stands_free(&without).unwrap_or_else(|e| panic!("seed {}: {e}", d.seed));
                assert_eq!(without.plans, bare, "seed {}", d.seed);
                let core = |h: &House| h.features[0].objects;
                assert!(core(&without) < core(&with), "seed {}", d.seed);
                seen += 1;
            }
            (Err(_), _) => {}
            (Ok(_), Err(e)) => panic!("seed {}: {e}", d.seed),
        }
    }
    assert!(seen >= 10, "{seen}");
}

/// The look the survey takes at the way into a garage, over the recorded
/// ground of the plot.
#[test]
fn a_car_gets_into_every_garage_on_a_plot() {
    let p = plot("watson");
    let mut seen = 0;
    let drawn = drawings()
        .into_iter()
        .step_by(4)
        .map(|d| (format!("seed {}", d.seed), d.plans));
    let left = ("control on the left".to_owned(), mirrored(&control()));
    for (name, plans) in drawn.chain([left, ("control".to_owned(), control())]) {
        let Ok(l) = on(p, &plans) else { continue };
        let Drive::Down(slope) = l.site.drive else {
            panic!("{name}: {:?}", l.site)
        };
        assert_eq!(drive::check(&l.plans, &l.site), Ok(()));
        let Ok(h) = house::resolve(&l.plans, Choices::default(), l.site, GAME) else {
            continue;
        };
        let track = h.shell.drive.as_ref().unwrap();
        let ruts = track.ruts();
        for bay in ruts.chunk_by(|a, b| a.bay == b.bay) {
            let found: Vec<_> = bay
                .iter()
                .map(|r| {
                    let ([x, y], top) = r.seen();
                    let u = if h.stand.mirrored { -x } else { x };
                    let ground = p.height(&l.stance, [u, y]).unwrap();
                    (
                        *r,
                        Some(super::super::world([
                            x,
                            y,
                            top.map_or(ground, |t| t.max(ground)),
                        ])),
                    )
                })
                .collect();
            let passed = track.passed(&found);
            assert!(passed.good(), "{name}: {} {slope:?}", passed.line());
        }
        let few = if h.plans[0].garage.bays.len() > 2 {
            5
        } else {
            4
        };
        println!("{name}: {slope:?}, {few} objects");
        seen += 1;
    }
    assert!(seen >= 10, "{seen}");
}

/// Every drawn house on every plot. The numbers go to the report.
#[test]
fn most_drawings_fit_every_plot() {
    let all = drawings();
    for p in PLOTS {
        let mut fits = 0;
        for d in &all {
            match on(p, &d.plans) {
                Ok(l) => {
                    fits += 1;
                    let s = &l.stance;
                    let away = (s.arrive[0] - s.door[0]).hypot(s.arrive[1] - s.door[1]);
                    println!(
                        "{} seed {}: {:?} yaw {} floor {:.2} m over the ground, wet {:.2}, view {:.2}, {} plants, door {:.0} {:.0}, arrives {away:.0} m away",
                        p.id, d.seed, d.plans[0].house, s.yaw, l.site.drop(), s.wet, s.view, s.hide.len(), s.door[0], s.door[1]
                    );
                    let way = super::super::super::plots::tests::way_in(p, &outline(&l.plans[0]), s);
                    assert_eq!(way, Ok(()), "{} seed {}", p.id, d.seed);
                }
                Err(e) => println!("{} seed {}: {:?} {e}", p.id, d.seed, d.plans[0].house),
            }
        }
        println!("{} takes {fits} of {} drawings", p.id, all.len());
        assert!(fits * 2 > all.len(), "{} takes {fits} of {}", p.id, all.len());
    }
}

#[test]
fn the_house_on_a_plot_is_the_house_of_the_drawing() {
    let plans = control();
    let l = on(plot("watson"), &plans).unwrap();
    let raise = |site| house::resolve(&plans, Choices::default(), site, GAME);
    let (here, field) = (raise(l.site).unwrap(), raise(Site::SURVEY).unwrap());
    assert_eq!(here.stand.site, l.site);
    // The test field lies too deep for entrance steps. A plot has them and the
    // drive. The furniture which comes last makes room for them. Of what stands
    // in the house on the field only groups are missing which are too large for
    // what is left over at the end.
    let steps = |h: &House| {
        let mut notes = h.shell.notes.iter().filter(|n| n.contains(" steps"));
        notes.any(|n| !n.contains(" 0 steps"))
    };
    assert!(steps(&here) && !steps(&field));
    let missing = |h: &House, want| h.features.iter().any(|f| f.want == want && f.refused == Some(house::FULL));
    let left_over = MAX_CLOSED - here.shell.pieces.len();
    assert_eq!(here.features.len(), field.features.len());
    let there = field.features[1..].iter().filter(|f| !missing(&field, f.want));
    // The first lamp whose place a box of the ceiling needs pays for another
    // blind, so of a hall only its own pieces are counted. The field has more
    // groups and can run out of light, and a lamp without light is taken down.
    let own = |h: &House, f: &house::Feature| match f.want {
        Some(Want::Salon(_, n)) => {
            let hall = &h.shell.terms.rooms.as_ref().unwrap().halls[n];
            let stands = |p: &&Piece| h.shell.pieces.contains(&p.prop) && hall.has(p);
            h.shell.furnishings.iter().flatten().filter(stands).count()
        }
        _ => f.objects,
    };
    for f in there {
        if missing(&here, f.want) {
            assert!(f.objects > left_over, "{f:?} with {left_over} left");
        } else {
            let same = here.features.iter().find(|g| g.want == f.want).unwrap();
            assert_eq!(same.refused, f.refused, "{f:?}");
            assert!(own(&here, same) >= own(&field, f), "{f:?}");
        }
    }
    // Its garden wall is where the plot looks at the water.
    let depth = plans[0].house.max[1];
    let [x, y, _] = here.stand.point(world([0., depth, 0.]));
    let (s, c) = l.site.yaw.to_radians().sin_cos();
    let [dx, dy] = [x - l.site.floor[0] + s * depth, y - l.site.floor[1] - c * depth];
    assert!(dx.hypot(dy) < 0.01, "{dx} {dy}");
}

#[test]
fn no_grass_grows_through_a_house_on_the_ground() {
    // The deepest floor a plot allows, and one on nearly level ground.
    let all = drawings().into_iter().map(|d| d.plans).chain([control()]);
    let mut most = 0;
    for (i, plans) in all.enumerate() {
        let drop = [2.04, 0.6][i % 2];
        let site = Site { street_z: Site::SURVEY.floor[2] - drop, ..Site::SURVEY };
        let Ok(h) = house::resolve(&plans, house::Choices::default(), site, house::tests::GAME) else {
            continue;
        };
        let on_ground = |p| h.stand.point(world(p));
        let spheres = grass::under(&h.plans[0], drop, None, on_ground);
        most = most.max(spheres.len());
        let boxes = h.shell.pieces.iter().filter_map(facade::bounds);
        // What stands on the ground or carries the floor.
        for (_, [a, b]) in boxes.filter(|(_, [a, b])| a[2] < 0.1 && b[2] < 1.) {
            // The ground lies between these two heights.
            for z in [-drop, -0.2] {
                for x in [a[0], (a[0] + b[0]) * 0.5, b[0]] {
                    for y in [a[1], (a[1] + b[1]) * 0.5, b[1]] {
                        let p = on_ground([x, y, z]);
                        assert!(spheres.iter().any(|s| s.covers(p)), "drawing {i} at {x} {y} {z}");
                    }
                }
            }
        }
    }
    println!("{most} spheres at most");
    assert!(most <= 40, "{most}");
    // High over the test field there is nothing to keep out.
    assert!(grass::under(&control()[0], Site::SURVEY.drop(), None, |p| p).is_empty());
}
