//! The player's house on the real plots, from the lines of the desk to its
//! pieces and back from the save.
use super::super::mansionplan::{self as drawn, Entrance, edit::Layout};
use super::super::mansiontrial::generated;
use super::deed::Records;
use super::model_tests::Fake;
use super::*;

/// Every fourth of the generated drawings, if its stairs have a place, as the
/// desk saves them.
fn drawings() -> Vec<(u64, Arc<Lines>)> {
    let mut all: Vec<_> = generated().into_iter().step_by(4).collect();
    all.retain(|(_, l)| super::super::mansionplan::flight::automatic(l).is_ok());
    all.into_iter().map(|(seed, l)| (seed, Arc::new(architect::lines_of(&l)))).collect()
}

#[test]
fn a_bought_house_stands_again_where_it_was() {
    let all = drawings();
    for plot in PLOTS {
        let mut prices = Vec::new();
        for (seed, lines) in &all {
            let what = format!("{} seed {seed}", plot.id);
            let (design, first) = match planned(&What::Preview(plot.id, lines.clone()), EMPTY_STREET, &Of::Parts) {
                Ok(p) => p,
                Err(No::Model(_) | No::Large) => panic!("{what}: no models were asked for"),
                Err(No::Said(why)) => {
                    // What the player reads, not the words of the builder.
                    println!("{what}: {why}");
                    assert!(why.ends_with('.') && !why.contains(':'), "{what}: {why}");
                    continue;
                }
            };
            let bought = Records { home: Some(design.deed.clone()), ..Records::default() };
            let saved = Records::read(&bought.lines());
            assert_eq!(saved, bought, "{what}");
            let (again, second) = planned(&What::Owned(saved.home.unwrap()), EMPTY_STREET, &Of::Parts).unwrap();
            assert!(first.pieces() == second.pieces(), "{what}");
            assert_eq!((&design.deed, &design.without, design.ground), (&again.deed, &again.without, again.ground), "{what}");
            assert_eq!(first.hidden(), second.hidden(), "{what}");
            // Everything of it is over the ground it takes up. Only the leaves of
            // the drive run on, under the ground which was measured there.
            let deed = &design.deed;
            let (s, c) = deed.yaw.to_radians().sin_cos();
            let buried = |[x, y, z]: Point| {
                let (x, y) = (x - deed.door[0], y - deed.door[1]);
                let ground = plot.height(&first.stance(), [c * x + s * y, c * y - s * x]);
                ground.is_some_and(|g| deed.door[2] + g > z)
            };
            for [x, y, z] in first.places() {
                let over = design.holds([x, y, deed.door[2]], 1.5);
                assert!(over || buried([x, y, z]), "{what}: {x} {y} {z}");
            }
            assert!(first.places().eq(second.places()), "{what}");
            assert!(!design.holds(design.deed.arrive, 2.), "{what}: the player would arrive in the house");
            // From there the prompt of the plot is still in reach.
            let ([x, y, _], [u, v, _]) = (plot.middle(), design.deed.arrive);
            assert!(flat([x, y], [u, v]) <= OFFER, "{what}: {x} {y} to {u} {v}");
            assert_eq!(design.without.contains(&"the garage".to_owned()), plot.id == "westkey" && garage(lines), "{what}");
            println!("{what}: {} dollars, left out: {}", design.deed.price, design.without.join(", "));
            prices.push(design.deed.price);
        }
        prices.sort_unstable();
        println!("{}: {} of {} houses, {:?} to {:?} dollars", plot.id, prices.len(), all.len(), prices.first(), prices.last());
        assert!(prices.len() + 1 >= all.len(), "{}: {}", plot.id, prices.len());
    }
}

/// A player who changes to a cheaper home by mistake goes back for nothing, also
/// after a load. So a change at no cost is made by a hold at the plot.
#[test]
fn the_way_back_to_a_dearer_home_costs_nothing() {
    for plot in PLOTS {
        let homes: Vec<_> = drawings().into_iter().filter_map(|(_, l)| Some((planned(&What::Preview(plot.id, l.clone()), EMPTY_STREET, &Of::Parts).ok()?.0.deed.clone(), l))).collect();
        let (cheap, cheap_lines) = homes.iter().min_by_key(|h| h.0.price).unwrap();
        let (dear, dear_lines) = homes.iter().max_by_key(|h| h.0.price).unwrap();
        assert!(cheap.price < dear.price, "{}", plot.id);
        let down = planned(&What::Change(dear.clone(), cheap_lines.clone()), EMPTY_STREET, &Of::Parts).unwrap().0;
        assert_eq!((down.deed.price, &down.deed.drawing), (dear.price, cheap_lines), "{}", plot.id);
        let saved = Records::read(&Records { home: Some(down.deed.clone()), ..Records::default() }.lines()).home.unwrap();
        let back = planned(&What::Change(saved.clone(), dear_lines.clone()), EMPTY_STREET, &Of::Parts).unwrap().0;
        assert_eq!((back.deed.price - saved.price, &back.deed.drawing), (0, dear_lines), "{}", plot.id);
    }
}

/// Every home on sale comes back from its save as it was bought, with a model
/// for each floor. Nobody has seen a higher one in the game. Whoever has a
/// drawing of it from before reads that at the plot, before paying.
#[test]
fn a_home_with_more_floors_than_are_sold_cannot_be_bought() {
    let ground = Layout::blank(8, 14, drawn::Design::default().garage).with_bays(0);
    let upper = Layout { upstairs: true, ..ground.clone() };
    for floors in 1..=architect::SOLD_FLOORS + 2 {
        let mut layouts = vec![upper.clone(); floors];
        layouts[0] = ground.clone();
        let lines = Arc::new(architect::lines_of(&layouts));
        for plot in PLOTS {
            // One without any models yet, or the same floor has another key.
            let of = || Of::Models(Arc::new(Fake::default()), false);
            let first = planned(&What::Preview(plot.id, lines.clone()), EMPTY_STREET, &of());
            if floors <= architect::SOLD_FLOORS {
                let (design, house) = first.unwrap();
                let what = format!("{floors} floors on {}", plot.id);
                assert!(house.of_models() && !design.less, "{what}");
                let bought = Records { home: Some(design.deed.clone()), ..Records::default() };
                let saved = Records::read(&bought.lines());
                assert_eq!(saved, bought, "{what}");
                let home = saved.home.unwrap();
                let (again, stands) = planned(&What::Owned(home.clone()), EMPTY_STREET, &of()).unwrap();
                assert_eq!((&again.deed, &again.without), (&design.deed, &design.without), "{what}");
                assert!(stands.pieces() == house.pieces(), "{what}");
                assert!(planned(&What::Change(home, lines.clone()), EMPTY_STREET, &of()).is_ok(), "{what}");
                continue;
            }
            let Err(No::Said(why)) = first else { panic!("{floors} floors") };
            assert_eq!(why, format!("{} Remove floors at the design office.", architect::NOT_SOLD));
        }
    }
}

fn garage(lines: &[String]) -> bool {
    let floors = architect::layouts(lines).unwrap();
    !floors[0].plan().unwrap().garage.bays.is_empty()
}

#[test]
fn the_price_is_made_of_metres_floors_and_the_plot() {
    let watson = &PLOTS[0];
    let size = Size { floors: 1, house: 100., small: 0., full: 0., marble: false };
    assert_eq!(price(watson, &size), 250_000 + 850_000);
    // 10 % of 100 and of 20 m2, 20 % of 30 m2, and the second floor.
    let size = Size { floors: 2, house: 100., small: 20., full: 30., marble: true };
    assert_eq!(price(watson, &size), 295_000 + 250_000 + 850_000);
    let size = Size { floors: 3, ..size };
    assert_eq!(price(watson, &size), 295_000 + 250_000 + 375_000 + 850_000);
    // To the next thousand.
    let size = Size { floors: 1, house: 100.2, small: 0., full: 0., marble: false };
    assert_eq!(price(watson, &size), 251_000 + 850_000);
}

#[test]
fn a_test_house_leaves_no_way_to_buy() {
    assert!(Own::beside(true).is_none());
    // Without one there is nothing to see until somebody asks for it.
    let own = Own::beside(false).unwrap();
    assert!(own.home.idle() && own.job.is_none() && own.ready.is_none() && !own.line);
}

#[test]
fn an_objective_counts_as_a_mission_when_it_stays() {
    let mut since = None;
    let looks = [(0, true), (1_900, true), (1_950, false), (2_000, true), (3_900, true), (4_000, true), (4_100, false)];
    let found = looks.map(|(now, shows)| lasts(&mut since, shows, now));
    assert_eq!(found, [false, false, false, false, false, true, false]);
}

/// A look at another floor at the desk is no new drawing.
#[test]
fn the_floor_on_the_desk_does_not_change_the_drawing() {
    for (seed, lines) in drawings() {
        let again = architect::lines_of(&architect::layouts(&lines).unwrap());
        assert_eq!(again, *lines, "{seed}");
    }
}

#[test]
fn the_nearest_plot_is_the_one_the_player_stands_on() {
    for plot in PLOTS {
        let at = plot.middle();
        assert_eq!(nearest(at).map(|(p, m)| (p.id, m)), Some((plot.id, at)));
    }
}

#[test]
fn a_load_brings_the_house_and_its_marker() {
    let home = || deed::with(|r| pins_of(r.home.as_deref(), true)).into_iter().find(|p| p.owned).map(|p| (p.at, p.name));
    let there = Some(([1., 2.5, 3.25], "Watson Bay Home".to_owned()));
    assert_eq!((home(), save_lines()), (None, Vec::new()));
    let (_, lines) = drawings().swap_remove(0);
    let deed = Arc::new(Deed {
        plot: "watson".into(),
        price: 1_000_000,
        door: [1., 2.5, 3.25],
        yaw: 45.,
        ground: 2.,
        street: 2.,
        arrive: [0., -20., 2.],
        drawing: lines,
    });
    assert!(deed::record(&deed, None));
    // One house for each save, and a change only of that one.
    assert!(!deed::record(&deed, None));
    let changed = Arc::new(Deed { price: 1_200_000, ..(*deed).clone() });
    assert!(!deed::record(&deed, Some(&changed)));
    assert!(deed::record(&changed, Some(&deed)) && deed::record(&deed, Some(&changed)));
    assert_eq!(home(), there);
    let saved = save_lines();
    restore(&[], 0, true);
    assert_eq!((home(), save_lines()), (None, Vec::new()));
    restore(&saved, 0, true);
    assert_eq!((home(), save_lines()), (there, saved));
    restore(&[], 0, true);
}

#[test]
fn the_map_shows_the_plots_only_to_a_player_with_a_drawing() {
    assert_eq!(pins_of(None, false), []);
    let names = pins_of(None, true).into_iter().map(|p| (p.name, p.owned)).collect::<Vec<_>>();
    assert_eq!(names, [("Watson Bay building plot".to_owned(), false), ("West Key building plot".to_owned(), false)]);
    assert!(names.len() <= most_pins());
}

/// The lines a save needs for a test run with a bought house. Get-MansionPlan.ps1
/// starts this and PlotHome.ps1 puts them into a copy of the test save. A house
/// that is too large for single parts has no such lines without its models, only
/// one with the reason.
#[test]
#[ignore = "writes the lines of one house for a run"]
fn write_the_home_of_a_plan_file() {
    let var = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("{name}"));
    let plot = PLOTS.iter().find(|p| p.id == var("PANDAMART_HOME_PLOT")).expect("a plot of shopplots.rs");
    let layouts = architect::file_layouts(&var("PANDAMART_HOME_PLAN"), None).unwrap();
    let models = std::env::var("PANDAMART_MANSION_MODELS").is_ok_and(|v| v == "1");
    let of = if models { Of::Models(Arc::new(Fake::default()), false) } else { Of::Parts };
    let what = What::Preview(plot.id, Arc::new(architect::lines_of(&layouts)));
    let (design, ready) = match planned(&what, EMPTY_STREET, &of) {
        Ok(house) => house,
        Err(No::Said(why)) if !models => {
            std::fs::write(var("PANDAMART_HOME_OUT"), format!("none {why}\n")).unwrap();
            return;
        }
        Err(why) => panic!("{why:?}"),
    };
    println!("{:?}, left out: {}", ready.size, design.without.join(", "));
    // Of models the house has fewer objects, and its front steps are part of the
    // ground floor, so no line of a log says where they are.
    let floors = layouts.len();
    let mut out = if models {
        format!("pieces {}\nmodels {floors}\n", ready.beside_floors() + floors)
    } else {
        format!("pieces {}\n", ready.pieces().len())
    };
    // Before the entrance steps and 2 m behind the front door, at the height of
    // the player's body. PlotHome.ps1 lets the player walk there.
    let plan = layouts[0].plan().unwrap();
    let front = plan.doors.iter().find(|d| matches!(d.entrance, Entrance::Front(_))).unwrap().span.center();
    let Deed { door: [x, y, floor], yaw, street, .. } = *design.deed;
    let (s, c) = yaw.to_radians().sin_cos();
    for (name, v, z) in [("steps", front[1] - 7., street), ("hall", front[1] + 2., floor)] {
        out += &format!("{name} {:.2},{:.2},{:.2}\n", x + c * front[0] - s * v, y + s * front[0] + c * v, z + 1.);
    }
    for [v, z] in ready.front_steps().into_iter().filter(|_| models) {
        out += &format!("riser {v:.2} {:.2}\n", z - floor);
    }
    for line in (Records { home: Some(design.deed.clone()), ..Records::default() }).lines() {
        out += &format!("save {line}\n");
    }
    std::fs::write(var("PANDAMART_HOME_OUT"), out).unwrap();
}

/// Run homescout-20261222-102133-309: the table was asked 0.3 ms after the old
/// house was deleted, and the new one was planned again for a full street.
#[test]
fn a_full_table_is_asked_again_just_after_a_house_went() {
    assert!(!still_counted(None, 5_000));
    for (now, waits) in [(5_000, true), (5_000 + LETS_GO - 1, true), (5_000 + LETS_GO, false)] {
        assert_eq!(still_counted(Some(5_000), now), waits);
    }
}
