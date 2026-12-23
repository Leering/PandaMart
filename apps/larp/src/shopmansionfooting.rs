//! What lies underfoot where a room has another floor than the house. The
//! survey once called floors sound which nobody saw: the grey stone of a dark
//! house covered the marble of its rooms (HomeScout 20261222-154312-003).
use super::super::{
    Role,
    mansionplan::{Plan, Rect},
};
use super::budget::Want;
use super::house::{Choices, House, resolve, tests::control};
use super::interior::{Furniture, Interior, Material, RoomChoice};
use super::preview::{Missing, missing};
use super::property::{drawings, leaving};
use super::site::Site;
use super::{Extra, MAX_CLOSED, explicit, facade, kerb, mm3, paint, sheet, ship, well};

/// How much lower every part of the stone in sight lies than the highest point
/// of any other stone at a spot of a floor.
fn covered(h: &House, at: [f32; 2], base: f32, shown: Material) -> f32 {
    let own = models(shown);
    let [mut face, mut below] = [f32::MIN; 2];
    for p in h.shell.pieces.iter().filter(|p| p.role == Role::Finish) {
        let Some((_, [a, b])) = facade::bounds(p) else {
            continue;
        };
        let here = (0..2).all(|i| a[i] <= at[i] && at[i] <= b[i]);
        let Some([low, _, high]) = sheet::drawn(&explicit(p)) else {
            continue;
        };
        if !here || (low - base).abs() > 0.1 {
            continue;
        }
        if own.contains(&p.model) {
            face = face.max(low);
        } else {
            below = below.max(high);
        }
    }
    below - face
}

/// Every room asks for the other stone than the house has.
fn mixed(plans: &[Plan], house: Material, furniture: Furniture) -> Interior {
    let other = match house {
        Material::Marble => Material::Stone,
        Material::Stone => Material::Marble,
    };
    let mut out = Interior::default();
    for (level, plan) in plans.iter().enumerate() {
        for room in 0..plan.rooms.len() {
            let own = RoomChoice {
                floor: Some(other),
                furniture,
                ..Default::default()
            };
            assert!(out.set_room(level, room, own));
        }
    }
    out
}

/// The houses of the property tests and the control house with each pair of
/// floors which differ.
fn houses(furniture: Furniture, check: impl Fn(&str, &House, Interior, Material)) {
    let mut all: Vec<_> = drawings()
        .into_iter()
        .map(|d| (format!("seed {}", d.seed), d.plans))
        .collect();
    all.push(("control".to_owned(), control()));
    let mut built = 0;
    for (name, plans) in all {
        for house in [Material::Marble, Material::Stone] {
            let interior = mixed(&plans, house, furniture);
            let mut choices = Choices::styled(None, interior);
            choices.exterior.floor = Some(house);
            let caps = leaving(MAX_CLOSED as i32);
            let Ok(h) = resolve(&plans, choices, Site::SURVEY, caps) else {
                continue;
            };
            built += 1;
            check(&format!("{name}, {house:?}"), &h, interior, house);
        }
    }
    assert!(built > 80, "{built}");
}

/// Models of the leaves which show a stone underfoot.
fn models(floor: Material) -> [u64; 2] {
    let stone = floor.stone();
    [stone.model(), stone.broad()].map(mm3)
}

/// The room at a place of a floor, a little away from its walls.
fn room_at(plan: &Plan, at: [f32; 2]) -> Option<usize> {
    let on = |r: &Rect| (0..2).all(|i| r.min[i] + 0.3 < at[i] && at[i] < r.max[i] - 0.3);
    plan.rooms.iter().position(|r| on(&r.floor))
}

/// Away from the walls one sees the stone which the player chose, on every
/// spot. A room which has to go without it is named at the desk.
#[test]
fn the_chosen_stone_is_the_highest_in_its_room() {
    let all = std::cell::Cell::new(0);
    houses(Furniture::None, |name, h, interior, house| {
        let named = missing(&h.plans, h, interior);
        let mut laid = 0;
        for (level, plan) in h.plans.iter().enumerate() {
            for i in 0..plan.rooms.len() {
                let want = Want::Floor(level, i);
                let has =
                    h.features.iter().any(|f| f.want == Some(want)) && h.shell.terms.takes(want);
                let said = [Missing::Floor(level, i), Missing::Wide(level, i)];
                let said = said.iter().any(|m| named.contains(m));
                assert!(has != said, "{name}: room {level} {i}: {has} {named:?}");
                laid += usize::from(has);
            }
        }
        all.set(all.get() + laid);
        for f in kerb::feet(&h.shell).iter().filter(|f| !f.tight) {
            let level = h.shell.decks[f.deck].level;
            let garage = h.shell.decks[f.deck].name == "garage";
            let room = room_at(&h.plans[level], f.at).filter(|_| !garage);
            let Some(room) = room else {
                continue;
            };
            let own = h.shell.terms.takes(Want::Floor(level, room))
                && !named.contains(&Missing::Wide(level, room));
            let floor = match (own, house) {
                (true, Material::Marble) | (false, Material::Stone) => Material::Stone,
                _ => Material::Marble,
            };
            assert!(
                models(floor).contains(&f.stone),
                "{name}: room {level} {room} shows {:016x} for {floor:?} at {:?}",
                f.stone,
                f.at
            );
            let base = level as f32 * super::WALL_HEIGHT;
            let over = covered(h, f.at, base, floor);
            assert!(
                over < 0.,
                "{name}: room {level} {room} by {over} at {:?}",
                f.at
            );
        }
    });
    println!("own floors laid: {}", all.get());
    assert!(all.get() > 100, "{}", all.get());
}

/// The player stands less than 2 cm under the stone one sees, in the rooms
/// and in the halls. The sheet itself is up to 2 mm off in the game.
#[test]
fn nobody_sinks_into_the_floor_of_a_room() {
    let deepest = std::cell::Cell::new(0f32);
    houses(Furniture::None, |name, h, _, _| {
        let solid = |p: &&Extra| p.role == Role::Finish && p.collision;
        let solid: Vec<_> = h.shell.pieces.iter().filter(solid).collect();
        let flights = ship::MODELS.map(mm3);
        let boxes: Vec<_> = solid
            .iter()
            .filter_map(|p| {
                let mut b = facade::bounds(p)?.1;
                // At its head the steel carries, and the box ends higher.
                if flights.contains(&p.model) {
                    b[1][2] -= ship::OVER;
                }
                Some(b)
            })
            .collect();
        let feet = kerb::feet(&h.shell);
        // Nobody stands in the opening for the stairs.
        let shafts = h.shell.climb.shafts.iter().enumerate();
        let open: Vec<_> = shafts.map(|(i, s)| (i + 1, well::opening(*s))).collect();
        let over = |f: &&kerb::Foot| {
            let level = (f.top / super::WALL_HEIGHT).round() as usize;
            let on = |r: &Rect| (0..2).all(|i| r.min[i] < f.at[i] && f.at[i] < r.max[i]);
            open.iter().any(|(l, r)| *l == level && on(r))
        };
        for f in feet.iter().filter(|f| !f.tight && !over(f)) {
            let here = boxes.iter().filter(|[a, b]| {
                (b[2] - f.top).abs() < 0.05 && (0..2).all(|i| a[i] <= f.at[i] && f.at[i] <= b[i])
            });
            let under = here.map(|b| f.top - b[1][2]).fold(f32::INFINITY, f32::min);
            assert!(
                (-0.001..kerb::SINK - 0.002).contains(&under),
                "{name}: {f:?} {under}"
            );
            deepest.set(deepest.get().max(under));
        }
    });
    println!(
        "own floors carry {:.4} m under the stone at most",
        deepest.get()
    );
}

/// The feet of the furniture of a room have the height of its floor.
#[test]
fn furniture_stands_on_the_floor_of_its_room() {
    houses(Furniture::Auto, |name, h, _, _| {
        let rooms = h.shell.terms.rooms.as_ref().unwrap();
        for f in &rooms.fitted {
            let (level, i) = (f.level, f.room);
            let on = paint::underfoot(&h.plans, rooms, &h.shell.terms, level, i);
            let middle = h.plans[level].rooms[i].floor.center();
            let base = level as f32 * super::WALL_HEIGHT;
            let tops = h.shell.pieces.iter().filter(|p| p.role == Role::Finish);
            let tops = tops.filter(|p| {
                let [a, b] = facade::bounds(p).map_or([[0.; 3]; 2], |b| b.1);
                (0..2).all(|i| a[i] <= middle[i] && middle[i] <= b[i])
            });
            let tops = tops.filter_map(|p| Some(sheet::top(&explicit(p))?[2] - base));
            let top = tops.filter(|z| z.abs() < 0.1).fold(f32::MIN, f32::max);
            // The leaves of the house lie on each other in up to four heights.
            let own = on.stand > paint::hall(rooms).stand;
            let deep = if own { 0. } else { well::DEEP };
            assert!(
                (-0.004 - deep..0.004).contains(&(top - on.stand)),
                "{name}: room {level} {i} stands at {} on {top}",
                on.stand
            );
        }
    });
}
